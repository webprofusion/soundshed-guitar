use crate::app_config;
use crate::app_state::{AppState, DropdownItem, PendingPresetAction, PresetFilter};
use crate::i18n::{tr, tr_args, tr_text, tr_upper};
use crate::model::{DensityMode, Page};
use crate::name_order::compare_names;
use crate::theme::{THEMES, Theme, apply_control_box, argb, backdrop_layers, set_alpha};
use crate::ui::control_bar::label_width;
use crate::ui::widgets::{
    ButtonLook, anchored_popover_pos, dressed, dropdown, icon_el, record_anchor, segmented, skinned_button,
};
use crate::ui_shared;
use rune::{Color, Cursor, El, ScrollSpec, SurfaceFit, col, el, row, spacer, text, text_input};
use serde_json::json;

/// Full WebView footer bar (`index.html` `#footer-bar`, `footer.css`): chain history and the A/B
/// pair, then four equal groups split by hairlines: demo audio (clip ▾, play, repeat, ⋯), the
/// centred tool icons (Setlists, Tuner, MIDI, Rec, Loop), the centred tempo (BPM, TAP, metronome,
/// click) and the Theme button on the right.
pub const FOOTER_H: f32 = 42.0;
const FT_BTN: f32 = 28.0;
const FT_ICON: f32 = 16.0;

/// `.footer-btn.footer-icon-btn`: 28 px, flat, the footer ink; tinted while on (`--footer-on-*`).
#[inline]
#[allow(clippy::too_many_arguments)]
fn ft_icon_btn<F>(
    key: &str,
    s: &AppState,
    theme: &Theme,
    icon: &str,
    on: bool,
    disabled: bool,
    ink: Option<Color>,
    on_click: F,
) -> El
where
    F: Fn(&mut AppState) + 'static,
{
    let face = ft_icon_btn_face(key, s, theme, icon, on, disabled, ink);

    if disabled { face } else { face.on_press(on_click) }
}

fn ft_icon_btn_face(
    key: &str,
    s: &AppState,
    theme: &Theme,
    icon: &str,
    on: bool,
    disabled: bool,
    ink: Option<Color>,
) -> El {
    let fg = ink.unwrap_or(if on { theme.text() } else { theme.text_secondary() });
    let b = row()
        .key(key)
        .role("button")
        .size(FT_BTN, FT_BTN)
        .center()
        .radius(6.0)
        .border(
            1.0,
            if on {
                set_alpha(theme.accent(), 0.62)
            } else {
                Color::TRANSPARENT
            },
        )
        .fill(if on { theme.accent_tint() } else { Color::TRANSPARENT })
        .hover_fill(if on {
            theme.accent_tint()
        } else {
            set_alpha(theme.text(), 0.10)
        })
        .child(icon_el(&s.assets, icon, FT_ICON, fg));

    if disabled {
        b.opacity(0.4).disabled(true).focusable(false)
    } else {
        b.focusable(true).cursor(Cursor::Pointer)
    }
}

/// `.footer-btn` with a text label (BPM, TAP, Theme).
#[inline]
fn ft_text_btn<F>(key: &str, s: &AppState, theme: &Theme, icon: Option<&str>, label: &str, on: bool, on_click: F) -> El
where
    F: Fn(&mut AppState) + 'static,
{
    ft_text_btn_face(key, s, theme, icon, label, on).on_press(on_click)
}

fn ft_text_btn_face(key: &str, s: &AppState, theme: &Theme, icon: Option<&str>, label: &str, on: bool) -> El {
    let mut b = row()
        .key(key)
        .role("button")
        .h(FT_BTN)
        .px(8.0)
        .gap(6.0)
        .center()
        .radius(6.0)
        .border(
            1.0,
            if on {
                set_alpha(theme.accent(), 0.62)
            } else {
                Color::TRANSPARENT
            },
        )
        .fill(if on { theme.accent_tint() } else { Color::TRANSPARENT })
        .hover_fill(if on {
            theme.accent_tint()
        } else {
            set_alpha(theme.text(), 0.10)
        })
        .focusable(true)
        .cursor(Cursor::Pointer);

    if let Some(ic) = icon {
        b = b.child(icon_el(&s.assets, ic, FT_ICON, theme.text_secondary()));
    }

    b.child(
        text(label)
            .font(theme.ui_font(12.0, 600.0))
            .color(if on { theme.text() } else { theme.text_secondary() }),
    )
}

/// The demo clip the footer select shows (a favourite riff reads "★ title").
fn demo_clip_label(s: &AppState) -> String {
    if let Some(tid) = s.client.active_demo_clip_id.strip_prefix("riff:") {
        s.client
            .ext
            .riffs
            .riffs
            .iter()
            .find(|r| r.take_id == tid)
            .map(|r| format!("★ {}", r.title))
            .unwrap_or_else(|| format!("★ {}", tr("common.riff")))
    } else {
        s.client
            .demo_clips
            .iter()
            .find(|c| c.id == s.client.active_demo_clip_id)
            .map(|c| c.name.clone())
            .unwrap_or_else(|| tr("app.guitarRiff01").to_string())
    }
}

/// Demo clips then favourite riffs, as the footer `<select>` lists them: (id, label).
fn demo_clip_choices(s: &AppState) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = s
        .client
        .demo_clips
        .iter()
        .map(|c| (c.id.clone(), c.name.clone()))
        .collect();

    for r in s
        .client
        .ext
        .riffs
        .riffs
        .iter()
        .filter(|r| r.favorite && !r.take_id.is_empty())
    {
        out.push((format!("riff:{}", r.take_id), format!("★ {}", r.title)));
    }

    out
}

fn select_demo_clip(s: &mut AppState, id: String) {
    s.client.active_demo_clip_id = id.clone();
    s.proto
        .set_app_setting(&mut s.client, app_config::DEMO_AUDIO_SELECTED_ID, json!(id));

    if s.client.demo_playing {
        s.proto.stop_demo_audio();
        s.proto.play_demo_source(&mut s.client);
    }
}

/// `.footer-ab-switch`: A and B joined in one box, the live slot tinted.
fn ab_switch(s: &AppState, theme: &Theme) -> El {
    let b_live = s.client.chain_history.active_slot_b;
    let cell = |key: &str, label: &str, on: bool, to_b: bool| {
        row()
            .key(key)
            .role("button")
            .h(FT_BTN - 6.0)
            .min_w(24.0)
            .px(7.0)
            .center()
            .radius(4.0)
            .border(
                1.0,
                if on {
                    set_alpha(theme.accent(), 0.62)
                } else {
                    Color::TRANSPARENT
                },
            )
            .fill(if on { theme.accent_tint() } else { Color::TRANSPARENT })
            .hover_fill(if on {
                theme.accent_tint()
            } else {
                set_alpha(theme.text(), 0.10)
            })
            .focusable(true)
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                if s.client.chain_history.active_slot_b != to_b {
                    s.toggle_ab();
                }
            })
            .child(text(label).font(theme.ui_font(12.0, 700.0)).color(if on {
                theme.text()
            } else {
                theme.text_secondary()
            }))
    };
    row()
        .key("ft/ab")
        .role("group")
        .h(FT_BTN)
        .padding(2.0)
        .gap(2.0)
        .center_y()
        .radius(6.0)
        .border(1.0, theme.border())
        .child(cell("ft/ab-a", "A", !b_live, false))
        .child(cell("ft/ab-b", "B", b_live, true))
        .help(tr("app.compareABChainSlots"))
}

pub fn build_wide_footer(s: &AppState, theme: &Theme) -> El {
    let narrow = s.viewport[0] < 1180.0;
    let divider = || el().w(1.0).h(24.0).fill(set_alpha(theme.text_secondary(), 0.24));

    let b_live = s.client.chain_history.active_slot_b;
    let history_group = row()
        .center_y()
        .gap(4.0)
        .child(
            ft_icon_btn(
                "ft/undo",
                s,
                theme,
                "ui-undo",
                false,
                s.client.chain_history.undo_stack.is_empty(),
                None,
                |s| s.undo_chain(),
            )
            .help(tr("app.undoSignalChainChange"))
            .help_keys(["Ctrl", "Z"]),
        )
        .child(
            ft_icon_btn(
                "ft/redo",
                s,
                theme,
                "ui-redo",
                false,
                s.client.chain_history.redo_stack.is_empty(),
                None,
                |s| s.redo_chain(),
            )
            .help(tr("app.redoSignalChainChange"))
            .help_keys(["Ctrl", "Y"]),
        )
        .child(ab_switch(s, theme))
        .child(
            ft_icon_btn("ft/ab-copy", s, theme, "ui-swap", false, false, None, |s| {
                s.copy_a_to_b();
                s.client.set_toast(if s.client.chain_history.active_slot_b {
                    tr("app.copiedBA")
                } else {
                    tr("app.copiedAB")
                });
            })
            .help(if b_live {
                tr("app.copyChainBToA")
            } else {
                tr("app.copyChainAToB")
            }),
        );

    // Demo audio: the clip select, play, repeat and the actions ⋯ (render).
    let choices = demo_clip_choices(s);
    let cur_id = s.client.active_demo_clip_id.clone();
    let ids: Vec<String> = choices.iter().map(|(id, _)| id.clone()).collect();
    let clip_dd = dropdown(
        "ft/demo-clip",
        s,
        theme,
        &demo_clip_label(s),
        Some(if narrow { 120.0 } else { 146.0 }),
        FT_BTN,
        choices
            .iter()
            .map(|(id, l)| DropdownItem::new(l.as_str(), *id == cur_id))
            .collect(),
        move |s, i| {
            if let Some(id) = ids.get(i) {
                select_demo_clip(s, id.clone());
            }
        },
    );
    let demo_group = row()
        .center_y()
        .gap(6.0)
        .child(clip_dd)
        .child(
            ft_icon_btn(
                "ft/demo-play",
                s,
                theme,
                if s.client.demo_playing { "ui-stop" } else { "ui-play" },
                s.client.demo_playing,
                false,
                None,
                |s| s.proto.toggle_demo_play(&mut s.client),
            )
            .help(if s.client.demo_playing {
                tr("common.stopDemoAudio")
            } else {
                tr("audio.playDemoAudio")
            }),
        )
        .child(
            ft_icon_btn(
                "ft/demo-loop",
                s,
                theme,
                "ui-repeat",
                s.client.demo_repeat,
                false,
                None,
                |s| {
                    s.client.demo_repeat = !s.client.demo_repeat;
                },
            )
            .help(tr("common.repeatDemoAudio")),
        )
        .child(record_anchor(
            ft_icon_btn(
                "ft/demo-more",
                s,
                theme,
                "ui-more",
                s.demo_clip_menu_open,
                false,
                None,
                |s| {
                    let open = !s.demo_clip_menu_open;
                    s.close_all_popovers();
                    s.demo_clip_menu_open = open;
                },
            )
            .help(tr("audio.demoAudioActions")),
            "anchor/demo-more",
        ));

    // Tools: icon buttons, centred (labels hide below the group's 330 px, as at 1280 wide).
    let mut tools_group = row()
        .center_y()
        .gap(6.0)
        .child(
            ft_icon_btn(
                "ft/setlists",
                s,
                theme,
                "ui-pads",
                s.page == Page::Setlist,
                false,
                None,
                |s| {
                    s.close_all_popovers();
                    s.page = if s.page == Page::Setlist {
                        Page::Chain
                    } else {
                        Page::Setlist
                    };
                },
            )
            .help(tr("app.setlists")),
        )
        .child(crate::ui::widgets::with_midi_learn(
            ft_icon_btn("ft/tuner", s, theme, "ui-tuner", s.tuner_modal_open, false, None, |s| {
                s.toggle_tuner();
            })
            .help(tr("common.tuner")),
            "global.tuner".to_string(),
            tr("common.tuner").to_string(),
        ))
        .child(
            ft_icon_btn("ft/midi", s, theme, "ui-midi", s.midi_modal_open, false, None, |s| {
                let open = !s.midi_modal_open;
                s.close_all_popovers();
                s.midi_modal_open = open;

                if open {
                    s.proto.get_automation();

                    if s.client.ext.automation.midi_log_enabled {
                        s.proto.set_midi_log_enabled(true);
                    }
                }
            })
            .help(tr("app.midiAutomation")),
        );

    if s.client.ext.feature_enabled("riffLibrary") {
        tools_group = tools_group.child(
            ft_icon_btn(
                "ft/rec",
                s,
                theme,
                "ui-dot",
                s.jam_riff_capture_open,
                false,
                Some(theme.error()),
                |s| {
                    let open = !s.jam_riff_capture_open;
                    s.close_all_popovers();
                    s.jam_riff_capture_open = open;
                },
            )
            .help(tr("app.recordRiff")),
        );
    }

    if s.looper_available() {
        tools_group = tools_group.child(
            ft_icon_btn("ft/loop", s, theme, "ui-loop", s.looper_strip_open, false, None, |s| {
                s.toggle_looper_strip()
            })
            .help(tr("app.looper")),
        );
    }

    if s.client.ext.feature_enabled("debugStateCapture") {
        tools_group = tools_group.child(
            ft_icon_btn("ft/debug-snap", s, theme, "ui-camera", false, false, None, |s| {
                s.proto
                    .send("captureDebugSnapshot", json!({ "source": "footer-button" }));
                s.client.set_toast(tr("app.capturingDebugSnapshot").to_string());
            })
            .help(tr("audio.captureDebugState")),
        );
    }

    let metro_editable = s.client.ext.metronome.editable;
    let bpm_text = tr_args(
        "common.bpm",
        &[("tempo", &format!("{:.0}", s.client.ext.metronome.bpm.round()))],
    );
    let bpm_btn = if theme.skin.tempo.face.drawn {
        let disp = &theme.skin.tempo;
        let bd = backdrop_layers(&theme.skin.backdrops.tempo, disp.face.box_.radius.min(12.0), |rel| {
            s.assets.image(rel)
        });
        let mut b = row()
            .key("ft/bpm")
            .role("button")
            .focusable(true)
            .h(26.0)
            .px(10.0)
            .center()
            .cursor(if metro_editable {
                Cursor::Pointer
            } else {
                Cursor::Default
            })
            .on_press(|s: &mut AppState| {
                if !s.client.ext.metronome.editable {
                    return;
                }

                let open = !s.bpm_popover_open;
                s.close_all_popovers();

                if open {
                    let cur_bpm = s.client.ext.metronome.bpm.round().clamp(30.0, 300.0);
                    s.metronome_bpm_edit = crate::text_field::TextEdit::new(format!("{cur_bpm:.0}"));
                }

                s.bpm_popover_open = open;
            });
        b = apply_control_box(b, &disp.face.box_, Some(disp.face.box_.radius.min(12.0)));

        for layer in bd {
            b = b.child(layer);
        }

        b.child(
            text(bpm_text)
                .font(theme.control_text_style(&disp.text))
                .color(argb(disp.text.colour)),
        )
    } else {
        ft_text_btn("ft/bpm", s, theme, None, &bpm_text, s.bpm_popover_open, |s| {
            if !s.client.ext.metronome.editable {
                return;
            }

            let open = !s.bpm_popover_open;
            s.close_all_popovers();

            if open {
                let cur_bpm = s.client.ext.metronome.bpm.round().clamp(30.0, 300.0);
                s.metronome_bpm_edit = crate::text_field::TextEdit::new(format!("{cur_bpm:.0}"));
            }

            s.bpm_popover_open = open;
        })
    };
    let tempo_group = row()
        .center_y()
        .gap(6.0)
        .child(record_anchor(
            bpm_btn
                .opacity(if metro_editable { 1.0 } else { 0.45 })
                .help(tr("app.setBpm")),
            "anchor/bpm",
        ))
        .child(
            ft_text_btn("ft/tap", s, theme, None, tr("common.tap"), false, |s| {
                if !s.client.ext.metronome.editable {
                    return;
                }

                if let Some(bpm) = s.client.ext.metronome.record_tap() {
                    s.proto.set_metronome_bpm(&mut s.client, bpm);
                }
            })
            .opacity(if metro_editable { 1.0 } else { 0.45 })
            .help(tr("app.tapTempo")),
        )
        .child(
            ft_icon_btn(
                "ft/metro-modal",
                s,
                theme,
                "ui-metronome",
                s.metronome_modal_open,
                false,
                None,
                |s| {
                    let open = !s.metronome_modal_open;
                    s.close_all_popovers();
                    s.metronome_modal_open = open;
                },
            )
            .help(tr("common.metronome")),
        )
        .child(
            ft_icon_btn(
                "ft/metro-click",
                s,
                theme,
                if s.client.ext.metronome.enabled {
                    "ui-stop"
                } else {
                    "ui-play"
                },
                s.client.ext.metronome.enabled,
                !metro_editable,
                None,
                |s| s.proto.toggle_metronome(&mut s.client),
            )
            .help(if s.client.ext.metronome.enabled {
                tr("common.stopMetronome")
            } else {
                tr("common.startMetronome")
            }),
        );

    let view_group = record_anchor(
        ft_text_btn(
            "ft/theme",
            s,
            theme,
            Some("ui-theme"),
            tr("common.theme"),
            s.theme_flyout_open,
            |s| {
                let open = !s.theme_flyout_open;
                s.close_all_popovers();
                s.theme_flyout_open = open;
            },
        )
        .help(tr("app.themeAndZoom")),
        "anchor/theme",
    );

    // `.footer-group { flex: 1 1 0 }` with a hairline and 16 px before each group. No group is
    // narrower than its buttons: where an equal share would be, the others give up the difference.
    let group = |content: El, align: u8| {
        let r = row().grow(1.0).h_full().center_y();

        let r = match align {
            1 => r.justify_center(),
            2 => r.justify_end(),
            _ => r,
        };

        r.child(content)
    };

    let bar = row()
        .w_full()
        .h(FOOTER_H)
        .px(12.0)
        .gap(if narrow { 10.0 } else { 16.0 })
        .center_y()
        .child(history_group)
        .child(divider())
        .child(group(demo_group, 0))
        .child(divider())
        .child(group(tools_group, 1))
        .child(divider())
        .child(group(tempo_group, 1))
        .child(divider())
        .child(group(view_group, 2));

    dressed(theme, &s.assets, theme.footer(), &theme.skin.backdrops.footer, 0.0, bar)
        .w_full()
        .h(FOOTER_H)
}

/// What the compact footer shows besides the demo clip, its play button and OPTIONS, the last to go
/// first. What doesn't fit is in the OPTIONS sheet (`footerFit.ts`).
#[derive(Clone, Copy, Debug, PartialEq)]
enum CompactItem {
    Record,
    Tempo,
    Metronome,
    Repeat,
    Undo,
}

struct CompactFit {
    shown: Vec<CompactItem>,
    /// OPTIONS says so in words only when that costs none of the others their place.
    options_label: bool,
    /// The clip chooser's width, which gives way before the recorder, tempo and metronome do.
    clip_w: f32,
}

impl CompactFit {
    const PAD: f32 = 10.0;
    const GAP: f32 = 6.0;
    const KEY: f32 = 24.0;
    const CLIP: std::ops::RangeInclusive<f32> = 76.0..=124.0;

    fn new(strip: f32, riffs: bool, tempo_w: f32, options_w: f32) -> Self {
        let all = if riffs { 5 } else { 4 };
        let labelled = Self::with_options(strip, riffs, tempo_w, options_w, true);

        if labelled.shown.len() == all {
            labelled
        } else {
            Self::with_options(strip, riffs, tempo_w, Self::KEY, false)
        }
    }

    fn with_options(strip: f32, riffs: bool, tempo_w: f32, options_w: f32, options_label: bool) -> Self {
        use CompactItem::*;
        // The chooser, play, the space before the tempo and OPTIONS are always there.
        let fixed = 2.0 * Self::PAD + Self::KEY + options_w + 3.0 * Self::GAP;
        let mut room = strip - fixed - Self::CLIP.start();
        let mut shown = Vec::new();

        for item in [Record, Tempo, Metronome, Repeat, Undo] {
            if item == Record && !riffs {
                continue;
            }

            let w = Self::GAP + if item == Tempo { tempo_w } else { Self::KEY };
            // Repeat and undo are a tap away in the sheet, so the clip's name comes before them.
            let clip = if matches!(item, Repeat | Undo) {
                Self::CLIP.end() - Self::CLIP.start()
            } else {
                0.0
            };

            if w + clip > room {
                break;
            }

            room -= w;
            shown.push(item);
        }

        Self {
            shown,
            options_label,
            clip_w: (Self::CLIP.start() + room).clamp(*Self::CLIP.start(), *Self::CLIP.end()),
        }
    }

    fn has(&self, item: CompactItem) -> bool {
        self.shown.contains(&item)
    }
}

/// Compact 36 px footer (shares demo clip dropdown & repeat with wide footer).
pub fn build_compact_footer(s: &AppState, theme: &Theme) -> El {
    let choices = demo_clip_choices(s);
    let cur_id = s.client.active_demo_clip_id.clone();
    let ids: Vec<String> = choices.iter().map(|(id, _)| id.clone()).collect();
    let bpm_label = tr_args(
        "common.bpm",
        &[("tempo", &format!("{:.0}", s.client.ext.metronome.bpm))],
    );
    let fit = CompactFit::new(
        s.compact_strip_width(),
        s.client.ext.feature_enabled("riffLibrary"),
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
            .map(|(id, l)| DropdownItem::new(l.as_str(), *id == cur_id))
            .collect(),
        move |s, i| {
            if let Some(id) = ids.get(i) {
                select_demo_clip(s, id.clone());
            }
        },
    );

    let bar = row()
        .w_full()
        .h(36.0)
        .px(10.0)
        .gap(6.0)
        .center_y()
        .child(clip_dd)
        .child(skinned_button(
            "cft/play",
            theme,
            &s.assets,
            if s.client.demo_playing {
                ButtonLook::Active
            } else {
                ButtonLook::Tool
            },
            Some(if s.client.demo_playing { "ui-stop" } else { "ui-play" }),
            None,
            Some(24.0),
            24.0,
            11.5,
            false,
            |s| s.proto.toggle_demo_play(&mut s.client),
        ))
        .children(fit.has(CompactItem::Repeat).then(|| {
            skinned_button(
                "cft/repeat",
                theme,
                &s.assets,
                if s.client.demo_repeat {
                    ButtonLook::Active
                } else {
                    ButtonLook::Tool
                },
                Some("ui-repeat"),
                None,
                Some(24.0),
                24.0,
                11.0,
                false,
                |s| s.client.demo_repeat = !s.client.demo_repeat,
            )
        }))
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
        }))
        // Riff capture is part of the Riff Library, so it goes when that feature is off (as the full footer).
        .children(fit.has(CompactItem::Record).then(|| {
            skinned_button(
                "cft/rec",
                theme,
                &s.assets,
                if s.jam_riff_capture_open {
                    ButtonLook::Unsaved
                } else {
                    ButtonLook::Tool
                },
                Some("ui-dot"),
                None,
                Some(24.0),
                24.0,
                11.0,
                false,
                |s| {
                    s.close_all_popovers();
                    s.jam_riff_capture_open = true;
                },
            )
        }))
        .child(spacer())
        .children(fit.has(CompactItem::Tempo).then(|| {
            let metro_editable = s.client.ext.metronome.editable;
            skinned_button(
                "cft/bpm",
                theme,
                &s.assets,
                ButtonLook::Tool,
                None,
                Some(&bpm_label),
                None,
                24.0,
                10.5,
                !metro_editable,
                |s| {
                    s.close_all_popovers();
                    s.metronome_modal_open = true;
                },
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
                Some("ui-metronome"),
                None,
                Some(24.0),
                24.0,
                12.0,
                !metro_editable,
                |s| s.proto.toggle_metronome(&mut s.client),
            )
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
            .help(tr("app.options")),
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
        .scroll(ScrollSpec::default())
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
                        .font(theme.ui_font(9.5, 700.0).tracking(0.8))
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
                        .font(theme.ui_font(9.0, 500.0))
                        .color(theme.modal_text_muted()),
                )
                .child(crate::ui::widgets::h_slider(
                    "bpm/slider",
                    theme,
                    (s.fit_w(240.0) - 68.0).max(80.0),
                    ((bpm - 30.0) / 270.0).clamp(0.0, 1.0) as f32,
                    (120.0 - 30.0) / 270.0,
                    |s, n| {
                        let b = (30.0 + (n as f64) * 270.0).round().clamp(30.0, 300.0);
                        s.proto.set_metronome_bpm(&mut s.client, b);
                    },
                ))
                .child(
                    text("300")
                        .font(theme.ui_font(9.0, 500.0))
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
        ));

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
    let card_w = s.fit_w(540.0);
    // A phone held upright has two tiles to a row, across the card.
    let narrow = s.is_narrow();
    let tile_w = if narrow { (card_w - 28.0 - 8.0) * 0.5 } else { 122.0 };
    let make_tile = |tinfo: &'static crate::theme::ThemeInfo| {
        let active = s.client.theme == tinfo.id;
        let tid = tinfo.id;
        let thumb_rel = format!("images/themes/thumbnails/{tid}.jpg");
        let mut preview = el().w(tile_w).h(58.0).fill(argb(tinfo.tokens.bg_primary));

        if let Some(px) = s.assets.image_sized(&thumb_rel, 144.0, 1.5) {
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
                    .center_y()
                    .child(
                        text(tinfo.label)
                            .font(theme.ui_font(11.0, 600.0))
                            .color(theme.modal_text()),
                    )
                    .child(spacer())
                    .child(if active {
                        icon_el(&s.assets, "ui-check", 12.0, theme.accent())
                    } else {
                        el().size(12.0, 12.0)
                    }),
            )
    };

    let mut grid = col().w_full().gap(8.0);

    for chunk in THEMES.chunks(if narrow { 2 } else { 4 }) {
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
    );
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

    let mut card = col()
        .key("theme-flyout/card")
        .w(card_w)
        .max_h(s.dialog_room())
        .scroll(ScrollSpec::default())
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
                                .font(theme.ui_font(8.5, 700.0).tracking(0.6))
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

    let x = (s.viewport[0] - 556.0).max(8.0);
    let y = (s.viewport[1] - if show_app_ui { 420.0 } else { 350.0 }).max(40.0);

    let card_h = if narrow {
        110.0 + THEMES.len().div_ceil(2) as f32 * 90.0
    } else {
        340.0
    } + if show_app_ui { 70.0 } else { 0.0 };
    let (tx, ty) = anchored_popover_pos(s, "anchor/theme", card_w + 8.0, s.fit_h(card_h), true, x, y);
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
pub fn build_demo_clip_menu_overlay(s: &AppState, theme: &Theme) -> El {
    let rates = ui_shared::RENDER_SAMPLE_RATES;
    let sr_cur = rates.iter().position(|r| s.client.demo_render_sample_rate == r.value);
    let cur_lbl = tr_text(rates[sr_cur.unwrap_or(0)].label);
    let sr_row = dropdown(
        "demo-menu/sr",
        s,
        theme,
        cur_lbl,
        Some(140.0),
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
    );

    let card = col()
        .key("demo-menu/card")
        .w(s.fit_w(280.0))
        .max_h(s.dialog_room())
        .scroll(ScrollSpec::default())
        .padding(10.0)
        .gap(8.0)
        .radius(10.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(10.0, 28.0, argb(0x88000000))
        .on_press(|_: &mut AppState| {})
        .child(
            text(tr_upper("audio.renderSampleRate"))
                .font(theme.ui_font(9.0, 700.0).tracking(0.7))
                .color(theme.modal_text_muted()),
        )
        .child(sr_row)
        .child(skinned_button(
            "demo-menu/render",
            theme,
            &s.assets,
            ButtonLook::Primary,
            None,
            Some(tr("app.renderWav")),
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

/// Compact Options sheet.
pub fn build_options_sheet_overlay(s: &AppState, theme: &Theme) -> El {
    let card_w = s.fit_w(360.0);
    let card = col()
        .key("options/card")
        .w(card_w)
        .max_h(s.dialog_room())
        .scroll(ScrollSpec::default())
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
                .child(
                    text(tr("common.options"))
                        .font(theme.title_font(14.0))
                        .color(theme.modal_text()),
                )
                .child(spacer())
                .child(skinned_button(
                    "options/close",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-close"),
                    None,
                    Some(26.0),
                    26.0,
                    13.0,
                    false,
                    |s| s.options_sheet_open = false,
                )),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(skinned_button(
                    "opt/undo",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-undo"),
                    Some(tr("common.undo")),
                    None,
                    28.0,
                    11.0,
                    s.client.chain_history.undo_stack.is_empty(),
                    |s| s.undo_chain(),
                ))
                .child(skinned_button(
                    "opt/redo",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-redo"),
                    Some(tr("common.redo")),
                    None,
                    28.0,
                    11.0,
                    s.client.chain_history.redo_stack.is_empty(),
                    |s| s.redo_chain(),
                ))
                .child(skinned_button(
                    "opt/ab",
                    theme,
                    &s.assets,
                    if s.client.chain_history.active_slot_b {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    None,
                    Some(if s.client.chain_history.active_slot_b {
                        tr("app.slotB")
                    } else {
                        tr("app.slotA")
                    }),
                    None,
                    28.0,
                    11.0,
                    false,
                    |s| s.toggle_ab(),
                )),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(skinned_button(
                    "opt/tuner",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-tuner"),
                    Some(tr("common.tuner")),
                    None,
                    28.0,
                    11.0,
                    false,
                    |s| {
                        s.options_sheet_open = false;
                        s.tuner_modal_open = true;
                        s.proto.tuner_action(
                            "start",
                            json!({ "referenceFrequency": s.client.ext.tuner.reference_hz }),
                        );
                        s.proto
                            .tuner_action("setLiveMode", json!({ "liveMode": s.client.ext.tuner.live_mode }));
                    },
                ))
                .child(skinned_button(
                    "opt/midi",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("app.midi")),
                    None,
                    28.0,
                    11.0,
                    false,
                    |s| {
                        s.options_sheet_open = false;
                        s.midi_modal_open = true;
                        s.proto.get_automation();

                        if s.midi_modal_tab == crate::app_state::MidiModalTab::MidiLog {
                            s.client.ext.automation.midi_log_enabled = true;
                            s.proto.set_midi_log_enabled(true);
                        }
                    },
                ))
                // Gated as the full footer's Loop button: the feature on and the host able to loop.
                .child(if s.looper_available() {
                    skinned_button(
                        "opt/looper",
                        theme,
                        &s.assets,
                        if s.looper_strip_open {
                            ButtonLook::Active
                        } else {
                            ButtonLook::Edged
                        },
                        Some("ui-loop"),
                        Some(tr("app.looper")),
                        None,
                        28.0,
                        11.0,
                        false,
                        |s| {
                            s.options_sheet_open = false;
                            s.toggle_looper_strip();
                        },
                    )
                } else {
                    el()
                }),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(skinned_button(
                    "opt/metro",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-metronome"),
                    Some(tr("common.metronome")),
                    None,
                    28.0,
                    11.0,
                    false,
                    |s| {
                        s.options_sheet_open = false;
                        s.metronome_modal_open = true;
                    },
                ))
                .child(skinned_button(
                    "opt/render",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("app.renderWav")),
                    None,
                    28.0,
                    11.0,
                    false,
                    |s| {
                        s.options_sheet_open = false;
                        s.proto.render_demo_audio(&s.client);
                    },
                )),
        )
        // On the bar where there is room for them.
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(skinned_button(
                    "opt/repeat",
                    theme,
                    &s.assets,
                    if s.client.demo_repeat {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    Some("ui-repeat"),
                    Some(tr("common.repeatDemoAudio")),
                    None,
                    28.0,
                    11.0,
                    false,
                    |s| {
                        s.client.demo_repeat = !s.client.demo_repeat;
                    },
                ))
                .children(s.client.ext.feature_enabled("riffLibrary").then(|| {
                    skinned_button(
                        "opt/rec",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-dot"),
                        Some(tr("app.recordRiff")),
                        None,
                        28.0,
                        11.0,
                        false,
                        |s| {
                            s.close_all_popovers();
                            s.jam_riff_capture_open = true;
                        },
                    )
                })),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(skinned_button(
                    "opt/theme",
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    Some("ui-theme"),
                    Some(&tr_args("app.theme", &[("label", &theme.label())])),
                    None,
                    30.0,
                    11.5,
                    false,
                    |s| {
                        s.options_sheet_open = false;
                        s.theme_flyout_open = true;
                    },
                ))
                .child(skinned_button(
                    "opt/wrap",
                    theme,
                    &s.assets,
                    if s.chain_wrap {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    Some("ui-wrap"),
                    Some(tr("app.wrap")),
                    None,
                    30.0,
                    11.5,
                    false,
                    |s| s.chain_wrap = !s.chain_wrap,
                )),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .gap(6.0)
                .child(
                    text(tr_upper("common.layout"))
                        .font(theme.ui_font(9.5, 700.0).tracking(0.8))
                        .color(theme.modal_text_muted()),
                )
                .child(spacer())
                .child(skinned_button(
                    "opt/d-auto",
                    theme,
                    &s.assets,
                    if s.client.density == DensityMode::Auto {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    None,
                    Some(tr("common.auto")),
                    None,
                    26.0,
                    11.0,
                    false,
                    |s| {
                        s.client.density = DensityMode::Auto;
                        s.proto
                            .set_app_setting(&mut s.client, app_config::UI_DENSITY, json!("auto"));
                    },
                ))
                .child(skinned_button(
                    "opt/d-full",
                    theme,
                    &s.assets,
                    if s.client.density == DensityMode::Full {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    None,
                    Some(tr("common.full")),
                    None,
                    26.0,
                    11.0,
                    false,
                    |s| {
                        s.client.density = DensityMode::Full;
                        s.proto
                            .set_app_setting(&mut s.client, app_config::UI_DENSITY, json!("full"));
                    },
                ))
                .child(skinned_button(
                    "opt/d-cmp",
                    theme,
                    &s.assets,
                    if s.client.density == DensityMode::Compact {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    None,
                    Some(tr("common.compact")),
                    None,
                    26.0,
                    11.0,
                    false,
                    |s| {
                        s.client.density = DensityMode::Compact;
                        s.proto
                            .set_app_setting(&mut s.client, app_config::UI_DENSITY, json!("compact"));
                    },
                )),
        );

    let x = (s.viewport[0] - 376.0).max(8.0);
    let y = (s.viewport[1] - 310.0).max(40.0);

    let (ox, oy) = anchored_popover_pos(s, "anchor/options", card_w, 330.0, true, x, y);
    el().key("options/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(argb(0x44000000))
        .on_press(|s: &mut AppState| s.options_sheet_open = false)
        .child(card.absolute(ox, oy))
}

/// WebView Preset Library Popover (`preset-library-popover.html`):
/// Presets / Multi-Rig tabs, left Folder Tree (`Recents`, `Favourites`, `All Presets`, nested folders),
/// Search + All/User/Factory, 5-star ratings, `+ Mixer`, Details modal trigger.
/// The chooser's Presets / Multi-Rig switch: full-round pills, the open one filled with the accent.
fn pc_pill(
    key: &str,
    theme: &Theme,
    label: &'static str,
    active: bool,
    on_press: impl Fn(&mut AppState) + 'static,
) -> El {
    row()
        .key(key.to_string())
        .role("tab")
        .focusable(true)
        .h(28.0)
        .px(14.0)
        .center()
        .radius(14.0)
        .fill(if active {
            theme.accent()
        } else {
            set_alpha(theme.modal_text(), 0.08)
        })
        .cursor(Cursor::Pointer)
        .on_press(on_press)
        .child(text(label).font(theme.ui_font(11.5, 700.0)).color(if active {
            theme.on_accent()
        } else {
            theme.modal_text()
        }))
}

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
    let mut filtered: Vec<_> = s
        .client
        .preset_list
        .iter()
        .filter(|p| {
            s.client.preset_passes_source(p)
                || effective == PresetFilter::Favorites && (factory_on || p.source != "factory")
        })
        .filter(|p| {
            if let Some(set) = &folder_preset_set
                && !set.contains(p.id.as_str())
            {
                return false;
            }

            match effective {
                PresetFilter::All => true,
                PresetFilter::Favorites => s.client.favorite_preset_ids.contains(&p.id),
                PresetFilter::Factory => p.source == "factory",
                PresetFilter::User => p.source != "factory",
            }
        })
        .filter(|p| {
            s.preset_chooser_tags.is_empty()
                || s.preset_chooser_tags
                    .iter()
                    .all(|sel| p.tags.iter().any(|t| t.eq_ignore_ascii_case(sel)))
        })
        .filter(|p| {
            query.is_empty()
                || p.name.to_lowercase().contains(&query)
                || p.category.to_lowercase().contains(&query)
                || p.description.to_lowercase().contains(&query)
                || p.tags.iter().any(|t| t.to_lowercase().contains(&query))
        })
        .collect();

    // Preserve MRU order in Recents; sort A–Z by name everywhere else (matches presets/filter.ts).
    if s.preset_chooser_folder == "__recents__" {
        filtered.sort_by_key(|p| {
            s.client
                .ext
                .preset_recents
                .iter()
                .position(|r| r == &p.id)
                .unwrap_or(usize::MAX)
        });
    } else {
        filtered.sort_by(|a, b| compare_names(&a.name, &b.name));
    }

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
    let narrow = s.is_narrow();
    let mut folder_tree = col().gap(3.0);
    folder_tree = if narrow {
        folder_tree.w_full()
    } else {
        folder_tree.w(176.0)
    };
    let make_folder_row = |id: String, name: String, count: usize, depth: usize| {
        let active = s.preset_chooser_folder == id;
        let id_click = id.clone();
        row()
            .key(format!("pc/fld/{id}"))
            .hover_group()
            .w_full()
            .h(25.0)
            .pl(8.0 + (depth as f32) * 12.0)
            .pr(8.0)
            .gap(6.0)
            .center_y()
            .radius(5.0)
            .fill(if active {
                theme.accent_tint()
            } else {
                Color::TRANSPARENT
            })
            .border(
                1.0,
                if active {
                    set_alpha(theme.accent(), 0.45)
                } else {
                    Color::TRANSPARENT
                },
            )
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
            .child(
                text(format!("{count}"))
                    .font(theme.ui_font(9.5, 600.0))
                    .color(theme.modal_text_muted()),
            )
    };

    // Filtered folder counts respecting active source filter (WebView presets/filter.ts parity)
    let visible_ids: std::collections::HashSet<&str> = s
        .client
        .preset_list
        .iter()
        .filter(|p| s.client.preset_passes_source(p))
        .filter(|p| match effective {
            PresetFilter::All => true,
            PresetFilter::Favorites => s.client.favorite_preset_ids.contains(&p.id),
            PresetFilter::Factory => p.source == "factory",
            PresetFilter::User => p.source != "factory",
        })
        .map(|p| p.id.as_str())
        .collect();
    let recents_cnt = s
        .client
        .ext
        .preset_recents
        .iter()
        .filter(|id| visible_ids.contains(id.as_str()))
        .count();
    let favs_cnt = s
        .client
        .favorite_preset_ids
        .iter()
        .filter(|id| visible_ids.contains(id.as_str()))
        .count();

    folder_tree = folder_tree
        .child(make_folder_row(
            "__recents__".into(),
            tr("common.recents").into(),
            recents_cnt,
            0,
        ))
        .child(make_folder_row(
            "__favorites__".into(),
            tr("common.favourites").into(),
            favs_cnt,
            0,
        ))
        .child(make_folder_row(
            "".into(),
            tr("common.allPresets").into(),
            visible_ids.len(),
            0,
        ));

    fn append_folder_tree_rows(
        folders: &[crate::model_ext::PresetFolder],
        visible_ids: &std::collections::HashSet<&str>,
        factory_ids: &std::collections::HashSet<&str>,
        depth: usize,
        out: &mut Vec<(String, String, usize, usize, bool)>,
    ) {
        let mut sorted: Vec<&crate::model_ext::PresetFolder> = folders.iter().collect();
        sorted.sort_by(|a, b| compare_names(&a.name, &b.name));

        for f in sorted {
            let mut ids = std::collections::HashSet::new();
            f.collect_all_preset_ids(&mut ids);
            let cnt = ids.iter().filter(|id| visible_ids.contains(id.as_str())).count();
            let all_factory = !ids.is_empty() && ids.iter().all(|id| factory_ids.contains(id.as_str()));
            let is_factory_fld = f.id.starts_with("factory") || f.id.starts_with("__") || all_factory;
            out.push((f.id.clone(), f.name.clone(), cnt, depth, is_factory_fld));
            append_folder_tree_rows(&f.children, visible_ids, factory_ids, depth + 1, out);
        }
    }

    if !s.client.ext.preset_folders.is_empty() {
        folder_tree = folder_tree.child(el().w_full().h(1.0).my(3.0).fill(theme.modal_border()));
        let factory_ids: std::collections::HashSet<&str> = s
            .client
            .preset_list
            .iter()
            .filter(|p| p.source == "factory")
            .map(|p| p.id.as_str())
            .collect();
        let mut flat = Vec::new();
        append_folder_tree_rows(&s.client.ext.preset_folders, &visible_ids, &factory_ids, 0, &mut flat);

        for (fid, fname, fcount, fdepth, is_factory_fld) in flat {
            let is_user_fld = !is_factory_fld;
            let mut r = make_folder_row(fid.clone(), fname.clone(), fcount, fdepth);

            if is_user_fld {
                let fid_ren = fid.clone();
                let fname_ren = fname.clone();
                let fid_del = fid.clone();
                let fname_del = fname.clone();
                r = r
                    .child(
                        el().key(format!("pc/fld-ren/{fid}"))
                            .size(18.0, 18.0)
                            .center()
                            .radius(4.0)
                            .hover_fill(set_alpha(theme.modal_text(), 0.12))
                            .group_opacity(0.0, 1.0)
                            .cursor(Cursor::Pointer)
                            .help(tr("common.renameFolder"))
                            .on_press(move |s: &mut AppState| {
                                s.ask_prompt(
                                    tr("common.renameFolder"),
                                    tr_args("app.enterANewNameFor", &[("fnameRen", &fname_ren)]),
                                    tr("app.folderName"),
                                    &fname_ren,
                                    tr("common.rename"),
                                    crate::app_state::ConfirmAction::RenamePresetFolder(fid_ren.clone()),
                                );
                            })
                            .child(icon_el(&s.assets, "ui-pencil", 9.0, theme.modal_text_muted())),
                    )
                    .child(
                        el().key(format!("pc/fld-del/{fid}"))
                            .size(18.0, 18.0)
                            .center()
                            .radius(4.0)
                            .hover_fill(set_alpha(theme.error(), 0.18))
                            .group_opacity(0.0, 1.0)
                            .cursor(Cursor::Pointer)
                            .help(tr("common.deleteFolder"))
                            .on_press(move |s: &mut AppState| {
                                s.ask_confirm(
                                    tr("common.deleteFolder2"),
                                    tr_args("app.deleteFolderPresetsInsideWill", &[("fnameDel", &fname_del)]),
                                    tr("common.delete"),
                                    crate::app_state::ConfirmAction::DeleteFolder(fid_del.clone()),
                                );
                            })
                            .child(icon_el(&s.assets, "ui-trash", 9.0, theme.modal_text_muted())),
                    );
            }

            folder_tree = folder_tree.child(r);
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
                        .single_line()
                        .label(tr("common.newFolderName"))
                        .placeholder(tr("common.newFolder"), theme.modal_text_muted())
                        .color(theme.modal_text())
                        .grow(1.0)
                        .min_w(0.0)
                        .on_edit(|s: &mut AppState| &mut s.preset_new_folder_name)
                        .on_submit(|s: &mut AppState, _tx| {
                            let name = s.preset_new_folder_name.text.trim().to_string();

                            if !name.is_empty() {
                                let parent = if s.preset_chooser_folder.is_empty()
                                    || s.preset_chooser_folder == "__recents__"
                                    || s.preset_chooser_folder == "__favorites__"
                                {
                                    ""
                                } else {
                                    s.preset_chooser_folder.as_str()
                                };
                                s.proto.create_preset_folder(&name, parent);
                                s.preset_new_folder_name = crate::text_field::TextEdit::new("");
                            }
                        }),
                ),
        )
        .child(skinned_button(
            "pc/add-fld",
            theme,
            &s.assets,
            ButtonLook::Tool,
            Some("ui-plus"),
            None,
            Some(24.0),
            24.0,
            11.0,
            s.preset_new_folder_name.text.trim().is_empty(),
            |s| {
                let name = s.preset_new_folder_name.text.trim().to_string();

                if !name.is_empty() {
                    let parent = if s.preset_chooser_folder.is_empty()
                        || s.preset_chooser_folder == "__recents__"
                        || s.preset_chooser_folder == "__favorites__"
                    {
                        ""
                    } else {
                        s.preset_chooser_folder.as_str()
                    };
                    s.proto.create_preset_folder(&name, parent);
                    s.preset_new_folder_name = crate::text_field::TextEdit::new("");
                }
            },
        ));

    let body = if s.preset_chooser_tab == crate::app_state::PresetChooserTab::MultiRig {
        // Multi-Rig Composite Presets tab
        let mut mr_list = col().w_full().gap(6.0);

        if s.client.ext.mixer.active_preset_ids.len() >= 2 {
            mr_list = mr_list.child(
                col()
                    .w_full()
                    .gap(5.0)
                    .pb(6.0)
                    .child(
                        row()
                            .w_full()
                            .gap(6.0)
                            .center_y()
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
                                            .single_line()
                                            .placeholder(tr("app.multiRigMixName"), theme.modal_text_muted())
                                            .color(theme.modal_text())
                                            .grow(1.0)
                                            .on_edit(|s: &mut AppState| &mut s.multi_rig_save_name),
                                    ),
                            )
                            .child(skinned_button(
                                "pc/mr-save",
                                theme,
                                &s.assets,
                                ButtonLook::Primary,
                                Some("ui-save"),
                                Some(tr("app.saveCurrentMix")),
                                None,
                                28.0,
                                10.5,
                                s.multi_rig_save_name.text.trim().is_empty(),
                                |s| {
                                    let name = s.multi_rig_save_name.text.trim().to_string();
                                    let desc = s.multi_rig_save_desc.text.trim().to_string();
                                    let tags: Vec<String> = s
                                        .multi_rig_save_tags
                                        .text
                                        .split(',')
                                        .map(|x| x.trim().to_string())
                                        .filter(|x| !x.is_empty())
                                        .collect();

                                    if !name.is_empty() {
                                        s.proto.save_composite_preset_with_tags(&name, &desc, &tags);
                                        s.client.set_toast(tr_args("app.savedMultiRigMix", &[("name", &name)]));
                                    }
                                },
                            )),
                    )
                    .child(
                        row()
                            .w_full()
                            .gap(6.0)
                            .child(
                                row()
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .h(26.0)
                                    .px(8.0)
                                    .center_y()
                                    .radius(6.0)
                                    .fill(theme.input())
                                    .border(1.0, theme.modal_border())
                                    .child(
                                        text_input(&s.multi_rig_save_desc, theme.ui_font(10.5, 400.0))
                                            .single_line()
                                            .label(tr("app.multiRigDescription"))
                                            .placeholder(tr("app.descriptionOptional"), theme.modal_text_muted())
                                            .color(theme.modal_text())
                                            .grow(1.0)
                                            .min_w(0.0)
                                            .on_edit(|s: &mut AppState| &mut s.multi_rig_save_desc),
                                    ),
                            )
                            .child(
                                row()
                                    .w(180.0)
                                    .h(26.0)
                                    .px(8.0)
                                    .center_y()
                                    .radius(6.0)
                                    .fill(theme.input())
                                    .border(1.0, theme.modal_border())
                                    .child(
                                        text_input(&s.multi_rig_save_tags, theme.ui_font(10.5, 400.0))
                                            .single_line()
                                            .label(tr("app.multiRigTags"))
                                            .placeholder(tr("app.tagsCommaSep"), theme.modal_text_muted())
                                            .color(theme.modal_text())
                                            .grow(1.0)
                                            .min_w(0.0)
                                            .on_edit(|s: &mut AppState| &mut s.multi_rig_save_tags),
                                    ),
                            ),
                    ),
            );
        }

        let mr_q = s.preset_search.text.trim().to_ascii_lowercase();

        for (cid, cname) in s
            .client
            .ext
            .mixer
            .composite_presets
            .iter()
            .filter(|(_, n)| mr_q.is_empty() || n.to_ascii_lowercase().contains(&mr_q))
        {
            let cid1 = cid.clone();
            let cid2 = cid.clone();
            let cname_del = cname.clone();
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
                    .child(
                        text(cname.as_str())
                            .font(theme.ui_font(12.0, 600.0))
                            .color(theme.modal_text())
                            .grow(1.0),
                    )
                    .child(skinned_button(
                        &format!("pc/mr-load/{cid}"),
                        theme,
                        &s.assets,
                        ButtonLook::Primary,
                        None,
                        Some(tr("common.load")),
                        None,
                        24.0,
                        10.5,
                        false,
                        move |s| {
                            s.request_preset_action(PendingPresetAction::LoadComposite(cid1.clone()));
                        },
                    ))
                    .child(skinned_button(
                        &format!("pc/mr-del/{cid}"),
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        Some("ui-trash"),
                        None,
                        Some(24.0),
                        24.0,
                        11.0,
                        false,
                        move |s| {
                            s.ask_confirm(
                                tr("effects.deleteMultiRigMix"),
                                tr_args("app.permanentlyDeleteMultiRigMix", &[("cnameDel", &cname_del)]),
                                tr("common.delete"),
                                crate::app_state::ConfirmAction::DeleteMultiRigPreset(cid2.clone()),
                            );
                        },
                    )),
            );
        }

        if s.client.ext.mixer.composite_presets.is_empty() {
            mr_list = mr_list.child(
                el().w_full().py(32.0).center().child(
                    text(tr("app.noSavedMultiRigMixes"))
                        .font(theme.ui_font(11.5, 500.0))
                        .color(theme.modal_text_muted()),
                ),
            );
        }

        col()
            .key("pc/scroll-mr")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .child(mr_list)
    } else {
        const PC_PAGE_SIZE: usize = 40;
        let total_pages = filtered.len().div_ceil(PC_PAGE_SIZE);
        let page = if total_pages == 0 {
            0
        } else {
            s.preset_chooser_page.min(total_pages - 1)
        };
        let start_i = page * PC_PAGE_SIZE;

        let mut list = col().w_full().gap(8.0).pr(6.0);

        for p in filtered.iter().skip(start_i).take(PC_PAGE_SIZE) {
            let active = p.id == s.client.active_preset_id;
            let loading = !active && p.id == s.client.loading_preset_id;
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
                                .color(if filled {
                                    theme.warning()
                                } else {
                                    set_alpha(theme.modal_text_muted(), 0.45)
                                }),
                        ),
                );
            }

            let path = crate::ui::tones::folder_path_for(&s.client.ext.preset_folders, &p.id).unwrap_or_default();
            let in_mixer = s.client.ext.mixer.active_preset_ids.iter().any(|x| x == &p.id);
            let row_el = col()
                .key(format!("pc/row/{}", p.id))
                .role("button")
                .focusable(true)
                .w_full()
                .px(12.0)
                .py(9.0)
                .gap(6.0)
                .radius(8.0)
                .fill(if active || loading {
                    set_alpha(theme.modal_text(), 0.08)
                } else {
                    theme.modal_bg_raised()
                })
                .border(
                    1.0,
                    if loading {
                        theme.accent()
                    } else if active {
                        theme.border_medium()
                    } else {
                        theme.modal_border()
                    },
                )
                .hover_fill(set_alpha(theme.modal_text(), 0.07))
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    s.request_preset_action(PendingPresetAction::LoadPreset(pid_load.clone()));
                })
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .child(
                            text(p.name.as_str())
                                .font(theme.ui_font(12.5, 700.0))
                                .color(theme.modal_text())
                                .truncate()
                                .grow(1.0)
                                .min_w(0.0),
                        )
                        .children(loading.then(|| {
                            text(tr("common.loading"))
                                .font(theme.ui_font(10.0, 600.0))
                                .color(theme.accent())
                        }))
                        .child(
                            el().size(18.0, 18.0)
                                .center()
                                .cursor(Cursor::Pointer)
                                .help(if fav {
                                    tr("common.removeFromFavourites")
                                } else {
                                    tr("common.addToFavourites")
                                })
                                .on_press(move |s: &mut AppState| {
                                    s.proto.set_preset_favorite(&mut s.client, &pid_fav, !fav);
                                })
                                .child(icon_el(
                                    &s.assets,
                                    if fav { "ui-heart-filled" } else { "ui-heart" },
                                    11.5,
                                    if fav {
                                        theme.preset_favorite()
                                    } else {
                                        theme.modal_text_muted()
                                    },
                                )),
                        )
                        .child(skinned_button(
                            &format!("pc/det/{}", p.id),
                            theme,
                            &s.assets,
                            ButtonLook::Plain,
                            None,
                            Some(tr("common.details")),
                            None,
                            22.0,
                            10.5,
                            false,
                            move |s| {
                                s.preset_chooser_open = false;
                                s.open_preset_details(&pid_det);
                            },
                        ))
                        .child(if s.client.ext.feature_enabled("multiRig") {
                            skinned_button(
                                &format!("pc/mix/{}", p.id),
                                theme,
                                &s.assets,
                                if in_mixer {
                                    ButtonLook::Active
                                } else {
                                    ButtonLook::Edged
                                },
                                if in_mixer { Some("ui-check") } else { None },
                                Some(if in_mixer {
                                    tr("app.inMixer2")
                                } else {
                                    tr("common.mixer")
                                }),
                                None,
                                22.0,
                                10.0,
                                false,
                                move |s| {
                                    if in_mixer {
                                        s.proto.remove_active_preset_from_mixer(&pid_mix);
                                        return;
                                    }

                                    s.proto.add_active_preset_to_mixer(&pid_mix);
                                },
                            )
                        } else {
                            el()
                        }),
                )
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .child(
                            el().px(6.0)
                                .py(2.0)
                                .radius(4.0)
                                .fill(set_alpha(theme.modal_text(), 0.09))
                                .child(
                                    text(if p.source == "factory" {
                                        tr("common.factory")
                                    } else {
                                        tr("common.user")
                                    })
                                    .font(theme.ui_font(9.0, 600.0))
                                    .color(theme.modal_text_secondary()),
                                ),
                        )
                        .child(
                            text(path)
                                .font(theme.ui_font(10.5, 400.0))
                                .color(theme.modal_text_muted())
                                .truncate()
                                .grow(1.0)
                                .min_w(0.0),
                        )
                        .child(
                            text(if rating == 0 {
                                tr("common.notRated")
                            } else {
                                tr("app.yourRating")
                            })
                            .font(theme.ui_font(10.0, 500.0))
                            .color(theme.modal_text_muted()),
                        )
                        .child(stars),
                );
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
                    .child(skinned_button(
                        "pc/prev-p",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-prev"),
                        Some(tr("common.prev")),
                        None,
                        22.0,
                        10.0,
                        page == 0,
                        |s| {
                            s.preset_chooser_page = s.preset_chooser_page.saturating_sub(1);
                        },
                    ))
                    .child(
                        text(tr_args(
                            "common.page3",
                            &[("page", &(page + 1)), ("total", &total_pages)],
                        ))
                        .font(theme.ui_font(10.5, 600.0))
                        .color(theme.modal_text_secondary()),
                    )
                    .child(skinned_button(
                        "pc/next-p",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-next"),
                        Some(tr("common.next")),
                        None,
                        22.0,
                        10.0,
                        page + 1 >= total_pages,
                        |s| {
                            s.preset_chooser_page += 1;
                        },
                    )),
            );
        }

        if filtered.is_empty() {
            list = list.child(
                el().w_full().py(24.0).center().child(
                    text(tr("app.noMatchingPresets"))
                        .font(theme.ui_font(12.0, 500.0))
                        .color(theme.modal_text_muted()),
                ),
            );
        }

        let export_folder_ids: Vec<String> = if let Some(set) = &folder_preset_set {
            s.client
                .preset_list
                .iter()
                .filter(|p| set.contains(p.id.as_str()))
                .map(|p| p.id.clone())
                .collect()
        } else {
            Vec::new()
        };
        let export_folder_name = if !folder.is_empty() && !folder.starts_with("__") {
            find_folder_recursive(&s.client.ext.preset_folders, folder)
                .map(|f| f.name.clone())
                .unwrap_or_else(|| tr("common.folder").to_string())
        } else {
            String::new()
        };
        let all_user_ids: Vec<String> = s
            .client
            .preset_list
            .iter()
            .filter(|p| p.source != "factory")
            .map(|p| p.id.clone())
            .collect();
        let mut export_row = row().w_full().gap(5.0).center_y().flex_wrap();

        if !export_folder_name.is_empty() && !export_folder_ids.is_empty() {
            let ids = export_folder_ids.clone();
            let nm = export_folder_name.clone();
            export_row = export_row.child(skinned_button(
                "pc/exp-fld",
                theme,
                &s.assets,
                ButtonLook::Edged,
                Some("ui-share"),
                Some(tr("app.exportFolder")),
                None,
                22.0,
                9.5,
                false,
                move |s| s.proto.export_preset_archive(&ids, &nm),
            ));
        }

        export_row = export_row.child(skinned_button(
            "pc/exp-all",
            theme,
            &s.assets,
            ButtonLook::Edged,
            Some("ui-share"),
            Some(tr("app.exportAll")),
            None,
            22.0,
            9.5,
            all_user_ids.is_empty(),
            move |s| s.proto.export_preset_archive(&all_user_ids, tr("app.allUserPresets")),
        ));

        let scroller = |k: &'static str, inner: El| {
            col()
                .key(k)
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(inner)
        };
        let folders = col()
            .min_h(0.0)
            .gap(6.0)
            .child(scroller("pc/scroll-folders", folder_tree))
            .child(export_row);
        let presets = col()
            .grow(1.0)
            .min_w(0.0)
            .min_h(0.0)
            .gap(8.0)
            .child(new_folder_bar)
            .child(scroller("pc/scroll-presets", list));

        // A phone held upright has the folders over the list, a few of them in view.
        if narrow {
            let folders_h = (s.viewport[1] * 0.28).min(180.0);
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(8.0)
                .child(folders.w_full().h(folders_h))
                .child(presets.w_full())
        } else {
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(10.0)
                .child(folders.w(172.0).h_full())
                .child(presets.h_full())
        }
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
        .child(
            text_input(&s.preset_search, theme.ui_font(11.5, 400.0))
                .single_line()
                .label(tr("app.searchPresets"))
                .placeholder(tr("common.searchPresets"), theme.modal_text_muted())
                .color(theme.modal_text())
                .grow(1.0)
                .min_w(0.0)
                .on_edit(|s: &mut AppState| {
                    s.preset_chooser_page = 0;
                    &mut s.preset_search
                }),
        );

    let card_w = s.fit_w((s.viewport[0] - 80.0).clamp(560.0, 760.0));
    // Below the preset bar, as the WebView's chooser drops from it.
    let card_h = s.fit_h((s.viewport[1] - if s.viewport[1] >= 700.0 { 236.0 } else { 116.0 }).clamp(360.0, 600.0));
    let top = if s.viewport[1] >= 700.0 {
        176.0
    } else {
        56.0_f32.min(s.viewport[1] - card_h - 8.0)
    };
    let head = || row().w_full().center_y().gap(8.0);
    let tabs = |head: El| {
        head.child(pc_pill(
            "pc/tab-p",
            theme,
            tr("common.presets"),
            s.preset_chooser_tab == crate::app_state::PresetChooserTab::Presets,
            |s| s.preset_chooser_tab = crate::app_state::PresetChooserTab::Presets,
        ))
        .child(if s.client.ext.feature_enabled("multiRig") {
            pc_pill(
                "pc/tab-mr",
                theme,
                tr("common.multiRig"),
                s.preset_chooser_tab == crate::app_state::PresetChooserTab::MultiRig,
                |s| s.preset_chooser_tab = crate::app_state::PresetChooserTab::MultiRig,
            )
        } else {
            el()
        })
    };
    let finds = |head: El| {
        let on_presets = s.preset_chooser_tab == crate::app_state::PresetChooserTab::Presets;
        head.child(search_box.w(0.0).grow(1.0).min_w(0.0))
            .child(if on_presets {
                chip(tr("common.all"), PresetFilter::All)
            } else {
                el()
            })
            .child(if on_presets {
                chip(tr("common.user"), PresetFilter::User)
            } else {
                el()
            })
            .child(if on_presets && factory_on {
                chip(tr("common.factory"), PresetFilter::Factory)
            } else {
                el()
            })
    };
    let close = skinned_button(
        "pc/close",
        theme,
        &s.assets,
        ButtonLook::Tool,
        Some("ui-close"),
        None,
        Some(24.0),
        24.0,
        12.5,
        false,
        |s| {
            s.preset_chooser_open = false;
            s.client.loading_preset_id.clear();
        },
    );
    let header = if narrow {
        col()
            .w_full()
            .gap(8.0)
            .child(tabs(head()).child(spacer()).child(close))
            .child(finds(head()))
    } else {
        finds(tabs(head())).child(close)
    };
    let card = col()
        .key("preset-chooser/card")
        .w(card_w)
        .h(card_h)
        .padding(14.0)
        .gap(10.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(12.0, 32.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(header)
        .child(if s.preset_chooser_tab == crate::app_state::PresetChooserTab::Presets {
            let mut tags = row().w_full().gap(4.0).center_y().flex_wrap();

            for tg in ui_shared::STANDARD_PRESET_TAGS {
                let on = s.preset_chooser_tags.iter().any(|t| t.eq_ignore_ascii_case(tg));
                let tg_owned = tg.to_string();
                tags = tags.child(
                    row()
                        .key(format!("pc/tag/{tg}"))
                        .role("button")
                        .focusable(true)
                        .h(22.0)
                        .px(8.0)
                        .center()
                        .radius(6.0)
                        .fill(if on { theme.accent_tint() } else { Color::TRANSPARENT })
                        .border(1.0, if on { theme.accent() } else { Color::TRANSPARENT })
                        .hover_fill(set_alpha(theme.modal_text(), 0.06))
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut AppState| {
                            let lower = tg_owned.to_lowercase();

                            if s.preset_chooser_tags.iter().any(|t| t.eq_ignore_ascii_case(&lower)) {
                                s.preset_chooser_tags.retain(|t| !t.eq_ignore_ascii_case(&lower));
                            } else {
                                s.preset_chooser_tags.insert(lower);
                            }

                            s.preset_chooser_page = 0;
                        })
                        .child(text(*tg).font(theme.ui_font(10.5, 500.0)).color(if on {
                            theme.accent()
                        } else {
                            theme.modal_text_secondary()
                        })),
                );
            }

            if !s.preset_chooser_tags.is_empty() {
                tags = tags.child(skinned_button(
                    "pc/tag-clear",
                    theme,
                    &s.assets,
                    ButtonLook::Plain,
                    None,
                    Some(tr("common.clear")),
                    None,
                    22.0,
                    10.0,
                    false,
                    |s| {
                        s.preset_chooser_tags.clear();
                        s.preset_chooser_page = 0;
                    },
                ));
            }

            tags
        } else {
            el()
        })
        .child(body);

    let x = ((s.viewport[0] - card_w) * 0.5).max(8.0);
    el().key("preset-chooser/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(argb(0x55000000))
        .on_press(|s: &mut AppState| {
            s.preset_chooser_open = false;
            s.client.loading_preset_id.clear();
        })
        .child(card.absolute(x, top))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_compact_footer_fits_every_phone() {
        for strip in 290..980 {
            let fit = CompactFit::new(strip as f32, true, 80.0, 80.0);
            let items: f32 = fit
                .shown
                .iter()
                .map(|i| 6.0 + if *i == CompactItem::Tempo { 80.0 } else { 24.0 })
                .sum();
            let options = if fit.options_label { 80.0 } else { 24.0 };
            assert!(
                20.0 + fit.clip_w + 24.0 + options + 18.0 + items <= strip as f32,
                "{strip}: {:?}",
                fit.shown
            );
        }

        assert_eq!(CompactFit::new(600.0, true, 80.0, 80.0).shown.len(), 5);
    }

    #[test]
    fn undo_leaves_the_compact_footer_first_and_record_last() {
        use CompactItem::*;
        let shown = |strip| CompactFit::new(strip, true, 80.0, 80.0).shown;
        assert_eq!(shown(390.0), [Record, Tempo, Metronome, Repeat]);
        assert_eq!(shown(320.0), [Record, Tempo, Metronome]);
        assert_eq!(shown(290.0), [Record, Tempo]);
    }

    #[test]
    fn options_is_an_icon_before_anything_leaves_the_bar() {
        let fit = |strip| CompactFit::new(strip, true, 80.0, 80.0);
        assert!(fit(472.0).options_label);
        assert!(!fit(471.0).options_label);
        assert_eq!(fit(471.0).shown.len(), 5);
    }
}

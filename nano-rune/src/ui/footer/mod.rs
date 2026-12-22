mod compact_and_popovers;
mod options_sheet;
mod preset_chooser;
mod preset_chooser_body;

pub use compact_and_popovers::{
    build_bpm_popover_overlay, build_compact_footer, build_demo_clip_menu_overlay, build_theme_flyout_overlay,
};
pub use options_sheet::build_options_sheet_overlay;
pub use preset_chooser::build_preset_chooser_overlay;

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
    let squeezed = s.viewport[0] < 960.0;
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
            .help(if s.client.chain_history.undo_stack.is_empty() {
                tr("app.nothingToUndoCtrlZ")
            } else {
                tr("app.undoSignalChainChange")
            })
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
            .help(if s.client.chain_history.redo_stack.is_empty() {
                tr("app.nothingToRedoCtrlShift")
            } else {
                tr("app.redoSignalChainChange")
            })
            .help_keys(["Ctrl", "Shift", "Z"]),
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
        Some(if squeezed {
            84.0
        } else if narrow {
            120.0
        } else {
            146.0
        }),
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
                |s| s.open_and_arm_riff_capture(),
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
        .gap(if squeezed { 3.0 } else { 6.0 })
        .child(record_anchor(
            bpm_btn
                .opacity(if metro_editable { 1.0 } else { 0.45 })
                .help(tr("app.setBpm")),
            "anchor/bpm",
        ))
        .children((!squeezed).then(|| {
            ft_text_btn("ft/tap", s, theme, None, tr("common.tap"), false, |s| {
                if !s.client.ext.metronome.editable {
                    return;
                }

                if let Some(bpm) = s.client.ext.metronome.record_tap() {
                    s.proto.set_metronome_bpm(&mut s.client, bpm);
                }
            })
            .opacity(if metro_editable { 1.0 } else { 0.45 })
            .help(tr("app.tapTempo"))
        }))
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
        if squeezed {
            ft_icon_btn(
                "ft/theme",
                s,
                theme,
                "ui-theme",
                s.theme_flyout_open,
                false,
                None,
                |s| {
                    let open = !s.theme_flyout_open;
                    s.close_all_popovers();
                    s.theme_flyout_open = open;
                },
            )
            .help(tr("app.themeAndZoom"))
        } else {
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
            .help(tr("app.themeAndZoom"))
        },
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
        .px(if squeezed { 6.0 } else { 12.0 })
        .gap(if squeezed {
            6.0
        } else if narrow {
            10.0
        } else {
            16.0
        })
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
    Setlists,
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
        let all = if riffs { 6 } else { 5 };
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

        for item in [Setlists, Record, Tempo, Metronome, Repeat, Undo] {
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

        assert_eq!(CompactFit::new(600.0, true, 80.0, 80.0).shown.len(), 6);
    }

    #[test]
    fn undo_leaves_the_compact_footer_first_and_setlists_last() {
        use CompactItem::*;
        let shown = |strip| CompactFit::new(strip, true, 80.0, 80.0).shown;
        assert_eq!(shown(420.0), [Setlists, Record, Tempo, Metronome, Repeat]);
        assert_eq!(shown(350.0), [Setlists, Record, Tempo, Metronome]);
        assert_eq!(shown(320.0), [Setlists, Record, Tempo]);
    }

    #[test]
    fn options_is_an_icon_before_anything_leaves_the_bar() {
        let fit = |strip| CompactFit::new(strip, true, 80.0, 80.0);
        assert!(fit(502.0).options_label);
        assert!(!fit(501.0).options_label);
        assert_eq!(fit(501.0).shown.len(), 6);
    }
}

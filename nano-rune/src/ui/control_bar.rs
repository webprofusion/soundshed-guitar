use crate::app_config;
use crate::app_state::{AppState, DropdownItem, PendingPresetAction};
use crate::i18n::{tr, tr_args, tr_upper};
use crate::model::{LevelReading, TelemetryState};
use crate::name_order::compare_names;
use crate::theme::{Theme, apply_control_box, argb, backdrop_layers, set_alpha, visible};
use crate::ui::fit_row::narrow_icon;
use crate::ui::plots;
use crate::ui::widgets::{
    ButtonLook, anchored_popover_pos, control_bar_knob_editable, dressed, dropdown, icon_el, icon_rect_el, level_meter,
    mini_toggle_switch, record_anchor, rotary_knob_editable, segmented, skinned_button, toggle_switch, with_midi_learn,
};
use crate::ui_shared;
use rune::{
    Align, Color, Cursor, El, LineCap, Link, Path, ScrollSpec, Shape, Span, canvas, col, el, rich, row, spacer, text,
    text_input,
};
use serde_json::json;

fn build_community_preview_banner(s: &AppState, theme: &Theme, key_suffix: &str) -> El {
    let ptitle = s.client.ext.previewing_community_title.clone();
    row()
        .w_full()
        .px(8.0)
        .py(3.0)
        .gap(8.0)
        .center_y()
        .radius(5.0)
        .fill(set_alpha(theme.accent(), 0.16))
        .border(1.0, set_alpha(theme.accent(), 0.45))
        .child(
            text(tr_args("app.previewingToneSharingPreset", &[("ptitle", &ptitle)]))
                .font(theme.ui_font(10.0, 600.0))
                .color(theme.accent())
                .truncate()
                .grow(1.0)
                .min_w(0.0),
        )
        .child(skinned_button(
            &format!("ctrl/stop-ts-prev/{key_suffix}"),
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(tr("common.stopPreview")),
            None,
            20.0,
            9.0,
            false,
            |s| {
                s.stop_community_preview();
            },
        ))
}

/// Compact 40 px top bar (identical to `nq-ref-dark.png`: `<`, preset pill + heart + Factory badge, `>`, New, Edit, Save, Random, Share, More, CONTROLS).
pub fn build_compact_top_bar(s: &AppState, theme: &Theme) -> El {
    // As the WebView's `@media (max-width: 540px)`: the preset has the first line to itself, with
    // CONTROLS and the actions under it.
    let strip = s.compact_strip_width();
    let two_lines = s.viewport[0] <= 540.0;
    let sharing = s.client.ext.feature_enabled("toneSharing");
    let show_publish = sharing && !two_lines;
    let extra_w = (if show_publish { 33.0 } else { 0.0 }) + 20.0; // +20 for chevrons on New & More
    let pill_beside = |controls_w: f32| strip - 2.0 * COMPACT_PAD - 7.0 * 33.0 - extra_w - 5.0 - controls_w;
    let controls_w = label_width(tr("app.controls")) + 20.0;
    // CONTROLS is its icon where its label would leave the preset's name too little room.
    let controls_icon = !two_lines && pill_beside(controls_w) < COMPACT_NAME_ROOM;
    let pill_w = if two_lines {
        strip - 2.0 * COMPACT_PAD - 2.0 * 33.0
    } else {
        pill_beside(if controls_icon { 28.0 } else { controls_w })
    };
    let preset_pill = build_preset_pill(s, theme, 30.0, pill_w >= COMPACT_BADGE_ROOM);
    let is_previewing = !s.client.ext.previewing_community_title.is_empty();
    let can_modify = s.client.active_preset.is_some() && !is_previewing;
    let is_factory = s
        .client
        .find_preset_summary(&s.client.active_preset_id)
        .is_some_and(|p| p.source == "factory")
        && !s.client.ext.feature_enabled("factoryPresetArchives");

    let line = || row().w_full().gap(5.0).center_y();
    let selector = line()
        .child(skinned_button(
            "top/prev",
            theme,
            &s.assets,
            ButtonLook::Soft,
            Some("ui-prev"),
            None,
            Some(28.0),
            28.0,
            16.0,
            false,
            |s| s.request_preset_action(PendingPresetAction::StepPreset(-1)),
        ))
        .child(preset_pill.grow(1.0).min_w(0.0))
        .child(skinned_button(
            "top/next",
            theme,
            &s.assets,
            ButtonLook::Soft,
            Some("ui-next"),
            None,
            Some(28.0),
            28.0,
            16.0,
            false,
            |s| s.request_preset_action(PendingPresetAction::StepPreset(1)),
        ));
    let mut actions = row()
        .gap(5.0)
        .center_y()
        .child(record_anchor(
            tb_btn(
                "top/new",
                s,
                theme,
                Some("ui-new"),
                None,
                true,
                true,
                TbLook::Tool(s.new_preset_menu_open),
                false,
                |s| {
                    let open = !s.new_preset_menu_open;
                    s.close_all_popovers();
                    s.new_preset_menu_open = open;
                },
            )
            .help(tr("common.newPreset")),
            "anchor/tb-new",
        ))
        .child(
            skinned_button(
                "top/edit",
                theme,
                &s.assets,
                ButtonLook::Tool,
                Some("ui-edit"),
                None,
                Some(28.0),
                28.0,
                13.0,
                !can_modify || (is_factory && !s.client.ext.composite_edit.active),
                |s| {
                    if s.client.ext.composite_edit.active {
                        let cid = s.client.ext.composite_edit.composite_id.clone();
                        crate::ui::designers::open_composite_editor_for_active(s, &cid);
                    } else {
                        open_save_modal(s, false);
                    }
                },
            )
            .help(tr("presets.editPresetDetails")),
        )
        .child(skinned_button(
            "top/save",
            theme,
            &s.assets,
            if s.client.active_preset_dirty {
                ButtonLook::Unsaved
            } else {
                ButtonLook::Tool
            },
            Some("ui-save"),
            None,
            Some(28.0),
            28.0,
            13.0,
            !can_modify,
            |s| {
                if s.client.ext.composite_edit.active {
                    let cid = s.client.ext.composite_edit.composite_id.clone();
                    crate::ui::designers::open_composite_editor_for_active(s, &cid);
                    return;
                }

                let is_factory = s
                    .client
                    .find_preset_summary(&s.client.active_preset_id)
                    .is_some_and(|p| p.source == "factory");

                if is_factory || s.client.active_preset_created {
                    open_save_modal(s, is_factory);
                } else {
                    s.proto.save_preset(&s.client);
                }
            },
        ))
        .child(skinned_button(
            "top/random",
            theme,
            &s.assets,
            ButtonLook::Tool,
            Some("ui-random"),
            None,
            Some(28.0),
            28.0,
            13.0,
            false,
            |s| s.request_preset_action(PendingPresetAction::RandomPreset),
        ));

    if show_publish {
        actions = actions.child(
            tb_btn(
                "top/publish",
                s,
                theme,
                Some("ui-upload"),
                None,
                false,
                true,
                TbLook::Share,
                !can_modify,
                |s| {
                    crate::ui::tones::open_publish_modal(s);
                },
            )
            .help(tr("presets.publishPresetToToneSharing")),
        );
    }

    actions = actions.child(record_anchor(
        tb_btn(
            "top/more",
            s,
            theme,
            Some("ui-more"),
            None,
            true,
            true,
            TbLook::Tool(s.preset_extra_menu_open),
            false,
            |s| {
                let open = !s.preset_extra_menu_open;
                s.close_all_popovers();
                s.preset_extra_menu_open = open;
            },
        )
        .help(tr("app.morePresetActions")),
        "anchor/tb-more",
    ));
    let controls = skinned_button(
        "top/controls",
        theme,
        &s.assets,
        if s.controls_sheet_open {
            ButtonLook::Active
        } else {
            ButtonLook::Edged
        },
        controls_icon.then_some("ui-sliders"),
        (!controls_icon).then_some(tr("app.controls")),
        controls_icon.then_some(28.0),
        28.0,
        14.0,
        false,
        |s| {
            let open = !s.controls_sheet_open;
            s.close_all_popovers();
            s.controls_sheet_open = open;
        },
    )
    .help(tr("app.controls"));
    let bar = col()
        .w_full()
        .min_h(42.0)
        .px(COMPACT_PAD)
        .py(5.0)
        .gap(4.0)
        .justify_center();
    let mut bar = if two_lines {
        bar.child(selector)
            .child(line().child(controls).child(spacer()).child(actions))
    } else {
        bar.child(
            line()
                .child(selector.w(0.0).grow(1.0).min_w(0.0))
                .child(actions)
                .child(controls),
        )
    };

    if !s.client.ext.previewing_community_title.is_empty() {
        bar = bar.child(build_community_preview_banner(s, theme, "compact"));
    }

    dressed(
        theme,
        &s.assets,
        theme.tertiary(),
        &theme.skin.backdrops.control_bar,
        0.0,
        bar,
    )
    .w_full()
    .min_h(42.0)
    .on_layout_tx(|s: &mut AppState, r, tx| {
        let inset = s.viewport[0] - r[2];

        if (s.compact_strip_inset - inset).abs() > 0.5 {
            s.compact_strip_inset = inset;
        } else {
            tx.live_only();
        }
    })
}

/// Either side of the compact top bar.
const COMPACT_PAD: f32 = 8.0;
/// The preset's badges show in a pill this wide or wider: the name needs the room more.
const COMPACT_BADGE_ROOM: f32 = 340.0;
/// The least a pill beside a labelled CONTROLS is left with.
const COMPACT_NAME_ROOM: f32 = 240.0;
const BADGE_ROOM: f32 = 280.0;
/// WebView `.preset-action-btn-label-essential` (`toolbar.css` `@media (max-width: 1320px)`):
/// NEW and PUBLISH spell out their labels above this viewport width when room allows.
const ESSENTIAL_LABELS_MIN_VIEWPORT: f32 = 1320.0;

/// How the preset keys are drawn in the room between the two knob groups. A row wider than that
/// would run under them, where no press reaches its ends.
#[derive(Clone, Copy, Debug, PartialEq)]
struct PresetKeys {
    /// NEW and PUBLISH spelt out beside their icons.
    essential_labels: bool,
    /// SAVE and SAVE AS spelt out beside their icons.
    labels: bool,
    dividers: bool,
    key_gap: f32,
    group_gap: f32,
}

impl PresetKeys {
    /// The sizes of a key, and of one with a caret, with labels and without.
    const KEY: [f32; 2] = [30.0, 28.0];
    const MENU: [f32; 2] = [40.0, 38.0];
    const KEY_GAP: [f32; 2] = [4.0, 6.0];
    const GROUP_GAP: [f32; 2] = [6.0, 8.0];

    fn estimated_width(self, sharing: bool) -> f32 {
        let size = if self.labels || self.essential_labels { 0 } else { 1 };
        let new_w = if self.essential_labels {
            43.0 + label_width(tr_upper("common.new"))
        } else {
            Self::MENU[size]
        };
        let edit_w = Self::KEY[size];
        let save_w = if self.labels {
            33.0 + label_width(tr_upper("common.save"))
        } else {
            Self::KEY[size]
        };
        let save_as_w = if self.labels {
            33.0 + label_width(tr_upper("common.saveAs"))
        } else {
            Self::KEY[size]
        };
        let group1 = new_w + edit_w + save_w + save_as_w + 3.0 * self.key_gap;
        let random_w = Self::KEY[size];
        let history_w = 2.0 * Self::KEY[size] + self.key_gap;
        let publish_w = if !sharing {
            0.0
        } else if self.essential_labels {
            33.0 + label_width(tr_upper("common.publish"))
        } else {
            Self::KEY[size]
        };
        let more_w = Self::MENU[size];
        let groups: f32 = if sharing { 5.0 } else { 4.0 };
        let dividers: f32 = if self.dividers { groups - 1.0 } else { 0.0 };
        let outer_gaps = (groups + dividers - 1.0).max(0.0);
        group1 + random_w + history_w + publish_w + more_w + dividers + outer_gaps * self.group_gap
    }

    /// The fullest row that fits `room`: NEW+PUBLISH above 1320 px, then SAVE+SAVE AS, then
    /// icon-only with dividers, then icon-only without dividers.
    fn that_fit(room: f32, viewport_w: f32, sharing: bool) -> Self {
        if viewport_w > ESSENTIAL_LABELS_MIN_VIEWPORT {
            let full = Self {
                essential_labels: true,
                labels: true,
                dividers: true,
                key_gap: Self::KEY_GAP[0],
                group_gap: Self::GROUP_GAP[0],
            };

            if full.estimated_width(sharing) <= room {
                return full;
            }
        }

        let saves = Self {
            essential_labels: false,
            labels: true,
            dividers: true,
            key_gap: Self::KEY_GAP[1],
            group_gap: Self::GROUP_GAP[1],
        };

        if saves.estimated_width(sharing) <= room {
            return saves;
        }

        let saves_tight = Self {
            essential_labels: false,
            labels: true,
            dividers: true,
            key_gap: Self::KEY_GAP[0],
            group_gap: Self::GROUP_GAP[0],
        };

        if saves_tight.estimated_width(sharing) <= room {
            return saves_tight;
        }

        let groups: f32 = if sharing { 5.0 } else { 4.0 };
        let keys_no_gaps = Self::MENU[1] + Self::KEY[1] * (if sharing { 7.0 } else { 6.0 }) + Self::MENU[1];
        let dividers: f32 = groups - 1.0;
        let divided_gaps: f32 = 4.0 + (groups + dividers - 1.0);
        let divided_gap = (room - keys_no_gaps - dividers) / divided_gaps;

        if divided_gap >= 3.0 {
            return Self {
                essential_labels: false,
                labels: false,
                dividers: true,
                key_gap: divided_gap.min(Self::KEY_GAP[1]),
                group_gap: divided_gap.min(Self::GROUP_GAP[1]),
            };
        }

        let plain_gaps: f32 = 4.0 + (groups - 1.0);
        let plain_gap = ((room - keys_no_gaps) / plain_gaps).clamp(1.0, Self::GROUP_GAP[0]);

        Self {
            essential_labels: false,
            labels: false,
            dividers: false,
            key_gap: plain_gap.min(Self::KEY_GAP[0]),
            group_gap: plain_gap,
        }
    }
}

/// No less than a key's label takes, so a row said to fit does.
pub(super) fn label_width(label: &str) -> f32 {
    label.chars().map(|c| if c.is_ascii() { 7.2 } else { 11.0 }).sum()
}

/// Wide collapsible Control Bar (matching WebView `control-bar.html` and Nano Q `WideFrame.cpp`:
/// input meter + IN / GATE / TRANSPOSE | preset toolbar + selector | EQ / DOUBLER / OUT + output meter & mute).
pub fn build_wide_control_bar(s: &AppState, theme: &Theme) -> El {
    let fold_btn = row()
        .key("ctrl/fold")
        .h(13.0)
        .px(6.0)
        .gap(4.0)
        .center_y()
        .opacity(0.38)
        .cursor(Cursor::Pointer)
        .on_press(|s: &mut AppState| {
            s.controls_collapsed = !s.controls_collapsed;
            let val = s.controls_collapsed;
            s.proto
                .set_app_setting(&mut s.client, app_config::UI_CONTROLS_COLLAPSED, json!(val));
        })
        .help(if s.controls_collapsed {
            tr("app.showControls")
        } else {
            tr("app.hideControls")
        })
        .child(icon_el(
            &s.assets,
            if s.controls_collapsed {
                "ui-chevron-down"
            } else {
                "ui-caret-up"
            },
            11.0,
            theme.text_muted(),
        ));

    if s.controls_collapsed {
        let mut collapsed = row().w_full().min_h(20.0).px(4.0).gap(8.0).center_y().child(
            fold_btn.child(
                text(tr_upper("app.controls"))
                    .font(theme.ui_font(10.0, 600.0).tracking(0.8))
                    .color(theme.text_muted()),
            ),
        );
        let has_preview = !s.client.ext.previewing_community_title.is_empty();

        if has_preview {
            collapsed = collapsed.child(
                build_community_preview_banner(s, theme, "collapsed")
                    .grow(1.0)
                    .min_w(0.0),
            );
        }

        let bar_h = if has_preview { 30.0 } else { 20.0 };
        return dressed(
            theme,
            &s.assets,
            theme.tertiary(),
            &theme.skin.backdrops.control_bar,
            0.0,
            collapsed,
        )
        .w_full()
        .h(bar_h);
    }

    let gc = &s.client.global_chain;

    let meter_col_w = if !theme.skin.gauge_face.is_empty() {
        theme.skin.gauge_width.max(68.0)
    } else {
        36.0
    };

    let is_1973 = theme.id() == "studio-1973";
    let stack_label = |label: &str| {
        let mut st = theme.control_text_style(&theme.skin.label);
        st.size = 9.0;
        let txt = if theme.skin.label.upper {
            label.to_uppercase()
        } else {
            label.to_string()
        };
        // Studio 1973 silk-screens cream legends (`--s73-cream`) onto its dark teak control bar
        // (`studio-1973-skin.css`), whereas `theme.skin.label.colour` is the softer effect-panel label.
        let col = if is_1973 {
            theme.text()
        } else {
            argb(theme.skin.label.colour)
        };
        text(txt).font(st).color(col)
    };

    let pill_btn_base = |key: &str, w: f32, h: f32, active: bool, active_col: Color| {
        el().key(key)
            .role("button")
            .focusable(true)
            .size(w, h)
            .center()
            .radius(h * 0.5)
            .fill(theme.elevated())
            .border(1.0, if active { active_col } else { theme.border() })
            .hover_fill(set_alpha(theme.text(), 0.08))
            .cursor(Cursor::Pointer)
    };

    // Left global group: Input meter (raw pre-trim signal) + Levelling chevron + IN + Input Mode + GATE (+ chevron) + TRANSPOSE
    let pick_raw_in: fn(&TelemetryState) -> LevelReading = |t| if t.has_raw_input { t.raw_input } else { t.input };
    let pickup_on = s.client.ext.feature_enabled("pickupMatch") && gc.pickup_enabled;
    let cal_open = s.input_levelling_flyout_open;
    let mut in_cal_btn = row()
        .key("ctrl/in-cal-btn")
        .role("button")
        .focusable(true)
        .h(16.0)
        .px(if pickup_on { 5.0 } else { 0.0 })
        .min_w(18.0)
        .gap(if pickup_on { 3.0 } else { 0.0 })
        .center()
        .radius(8.0)
        .fill(if cal_open {
            set_alpha(theme.accent(), 0.14)
        } else {
            theme.elevated()
        })
        .border(1.0, if cal_open { theme.accent() } else { theme.border() })
        .hover_fill(set_alpha(theme.text(), 0.08))
        .hover_border(theme.accent())
        .cursor(Cursor::Pointer)
        .on_press(|s: &mut AppState| {
            let open = !s.input_levelling_flyout_open;
            s.close_all_popovers();

            if open && s.client.ext.feature_enabled("pickupMatch") && s.client.global_chain.pickup_enabled {
                s.input_levelling_tab = crate::app_state::InputLevellingTab::PickupMatch;
            }

            s.input_levelling_flyout_open = open;
        })
        .help(if pickup_on {
            tr("app.inputLevellingPickupMatchActive")
        } else {
            tr("common.inputLevelling")
        });

    if pickup_on {
        in_cal_btn = in_cal_btn.child(text(tr("app.pu")).font(theme.ui_font(8.0, 800.0)).color(if cal_open {
            theme.accent()
        } else {
            theme.text_secondary()
        }));
    }

    in_cal_btn = in_cal_btn.child(icon_el(
        &s.assets,
        "ui-chevron-down",
        10.0,
        if cal_open {
            theme.accent()
        } else {
            theme.text_secondary()
        },
    ));

    let in_meter = col()
        .w(meter_col_w)
        .mt(2.0)
        .items_center()
        .gap(4.0)
        .child(meter_readout("ctrl/in-readout", theme, s, pick_raw_in, meter_col_w))
        .child(level_meter("ctrl/in-meter", theme, s, pick_raw_in, 54.0))
        .child(record_anchor(in_cal_btn, "anchor/in-levelling"));

    let im = &s.client.ext.input_mode;
    let mode_label = im.shown().map_or(tr("audio.monoIn1"), |o| o.name.as_str());
    let mode_ink = if !im.fallback.is_empty() || im.shares_plugins() {
        theme.warning()
    } else if is_1973 {
        theme.text_secondary()
    } else {
        theme.text_tertiary()
    };

    let in_knob = col()
        .min_w(67.0)
        .items_center()
        .gap(8.0)
        .child(row().h(22.0).center().child(stack_label(tr("common.in"))))
        .child(
            col()
                .items_center()
                .gap(2.0)
                .child(with_midi_learn(
                    control_bar_knob_editable(
                        s,
                        "ctrl/in-gain",
                        theme,
                        ((gc.input_gain_db + 12.0) / 24.0).clamp(0.0, 1.0) as f32,
                        0.5,
                        tr("common.in"),
                        &format!("{:+.1} dB", gc.input_gain_db),
                        format!("{:.1}", gc.input_gain_db),
                        Some(46.0),
                        false,
                        None,
                        |s, norm| {
                            let db = ((norm as f64) * 24.0 - 12.0).clamp(-12.0, 12.0);
                            s.client.global_chain.input_gain_db = db;
                            s.proto.set_global_chain_param("input.gain", json!(db));
                        },
                        |s, v| {
                            let db = v.clamp(-12.0, 12.0);
                            s.client.global_chain.input_gain_db = db;
                            s.proto.set_global_chain_param("input.gain", json!(db));
                        },
                    ),
                    "global.inputTrim".to_string(),
                    tr("app.globalInputTrim").to_string(),
                ))
                .child(record_anchor(
                    row()
                        .key("ctrl/in-mode")
                        .role("button")
                        .focusable(true)
                        .h(14.0)
                        .px(4.0)
                        .gap(2.0)
                        .center_y()
                        .radius(7.0)
                        .fill(if s.input_mode_flyout_open {
                            set_alpha(theme.text(), 0.08)
                        } else {
                            Color::TRANSPARENT
                        })
                        .hover_fill(set_alpha(theme.text(), 0.08))
                        .cursor(Cursor::Pointer)
                        .on_press(|s: &mut AppState| {
                            let open = !s.input_mode_flyout_open;
                            s.close_all_popovers();

                            if open {
                                s.hide_other_input_hint();
                            }

                            s.input_mode_flyout_open = open;
                        })
                        .help(mode_label)
                        .child(
                            text(mode_label)
                                .min_w(49.0)
                                .align(Align::Center)
                                .font(theme.ui_font(10.0, 500.0))
                                .color(mode_ink),
                        )
                        .child(icon_el(&s.assets, "ui-chevron-down", 8.0, mode_ink)),
                    "anchor/input-mode",
                )),
        );

    let gate_more_btn = record_anchor(
        pill_btn_base(
            "ctrl/gate-more",
            16.0,
            14.0,
            s.gate_settings_flyout_open,
            theme.accent(),
        )
        .help(tr("app.gateSettings"))
        .on_press(|s: &mut AppState| {
            let open = !s.gate_settings_flyout_open;
            s.close_all_popovers();
            s.gate_settings_flyout_open = open;
        })
        .child(icon_el(&s.assets, "ui-chevron-down", 9.0, theme.text_secondary())),
        "anchor/gate-cfg",
    );

    let gate_cell = col()
        .min_w(57.0)
        .items_center()
        .gap(8.0)
        .child(
            row()
                .h(22.0)
                .center()
                .gap(6.0)
                .child(stack_label(tr("common.gate")))
                .child(mini_toggle_switch("ctrl/gate-on", theme, gc.gate_enabled, |s| {
                    s.client.global_chain.gate_enabled = !s.client.global_chain.gate_enabled;
                    let on = s.client.global_chain.gate_enabled;
                    s.proto.set_global_chain_param("gate.enabled", json!(on));
                })),
        )
        .child(control_bar_knob_editable(
            s,
            "ctrl/gate-thresh",
            theme,
            ((gc.gate_threshold_db + 80.0) / 80.0).clamp(0.0, 1.0) as f32,
            0.25,
            tr("common.gate"),
            &format!("{:.0} dB", gc.gate_threshold_db),
            format!("{:.0}", gc.gate_threshold_db),
            Some(37.0),
            !gc.gate_enabled,
            Some(gate_more_btn),
            |s, norm| {
                let db = ((norm as f64) * 80.0 - 80.0).clamp(-80.0, 0.0);
                s.client.global_chain.gate_threshold_db = db;
                s.proto.set_global_chain_param("gate.threshold", json!(db));
            },
            |s, v| {
                let db = v.clamp(-80.0, 0.0);
                s.client.global_chain.gate_threshold_db = db;
                s.proto.set_global_chain_param("gate.threshold", json!(db));
            },
        ));

    let transpose_cell = col()
        .min_w(59.0)
        .items_center()
        .gap(8.0)
        .child(row().h(22.0).center().child(stack_label(tr("common.transpose"))))
        .child(control_bar_knob_editable(
            s,
            "ctrl/transpose",
            theme,
            ((gc.transpose_semitones + 12.0) / 24.0).clamp(0.0, 1.0) as f32,
            0.5,
            tr("common.transpose"),
            &format!("{:+.0} st", gc.transpose_semitones),
            format!("{:.0}", gc.transpose_semitones),
            None,
            false,
            None,
            |s, norm| {
                let st = ((norm as f64) * 24.0 - 12.0).round().clamp(-12.0, 12.0);
                s.client.global_chain.transpose_semitones = st;
                s.proto.set_global_chain_param("transpose.semitones", json!(st as i32));
                s.proto
                    .set_global_chain_param("transpose.enabled", json!(st.abs() > 0.1));
            },
            |s, v| {
                let st = v.round().clamp(-12.0, 12.0);
                s.client.global_chain.transpose_semitones = st;
                s.proto.set_global_chain_param("transpose.semitones", json!(st as i32));
                s.proto
                    .set_global_chain_param("transpose.enabled", json!(st.abs() > 0.1));
            },
        ));

    // WebView `.control-bar-body-inner` & `.control-bar-group` clamps.
    let outer_pad = (s.viewport[0] * 0.03).round().clamp(18.0, 44.0);
    let col_gap = (s.viewport[0] * 0.03).round().clamp(24.0, 56.0);
    let cell_gap = (s.viewport[0] * 0.016).round().clamp(12.0, 24.0);
    let measured = |side: usize| {
        move |s: &mut AppState, r: [f32; 4], tx: &mut rune::Tx| {
            if (s.control_bar_sides[side] - r[2]).abs() > 0.5 {
                s.control_bar_sides[side] = r[2];
            } else {
                tx.live_only();
            }
        }
    };
    let left_group = row()
        .items_start()
        .gap(cell_gap)
        .on_layout_tx(measured(0))
        .child(in_meter)
        .child(in_knob)
        .child(gate_cell)
        .child(transpose_cell);

    // Centre: Preset Toolbar over Preset Selector
    let can_back = s.client.preset_trail_pos > 0;
    let can_fwd = s.client.preset_trail_pos + 1 < s.client.preset_trail.len();
    let sharing = s.client.ext.feature_enabled("toneSharing");
    let left_w = if s.control_bar_sides[0] > 1.0 {
        s.control_bar_sides[0]
    } else {
        meter_col_w + 67.0 + 57.0 + 59.0 + 3.0 * cell_gap
    };
    let right_w = if s.control_bar_sides[1] > 1.0 {
        s.control_bar_sides[1]
    } else {
        48.0 + 68.0 + 46.0 + 16.0 + meter_col_w + 2.0 * cell_gap
    };
    let room = (s.viewport[0] - 2.0 * (outer_pad + col_gap) - left_w - right_w).max(0.0);
    let toolbar_room = (room.min(800.0) - 16.0).max(0.0);
    let keys = PresetKeys::that_fit(toolbar_room, s.viewport[0], sharing);
    let tight = !(keys.labels || keys.essential_labels);
    let save_lbl = |label: &'static str| keys.labels.then_some(label);
    let essential_lbl = |label: &'static str| keys.essential_labels.then_some(label);
    let vdiv = || {
        keys.dividers
            .then(|| el().w(1.0).h(24.0).fill(set_alpha(theme.text(), 0.14)))
    };

    let is_factory = s
        .client
        .find_preset_summary(&s.client.active_preset_id)
        .is_some_and(|p| p.source == "factory")
        && !s.client.ext.feature_enabled("factoryPresetArchives");

    let is_previewing = !s.client.ext.previewing_community_title.is_empty();
    let save_disabled = s.client.active_preset.is_none() || is_factory || is_previewing;
    let group1 = row()
        .center_y()
        .gap(keys.key_gap)
        .child(record_anchor(
            tb_btn(
                "tb/new",
                s,
                theme,
                Some("ui-new"),
                essential_lbl(tr_upper("common.new")),
                true,
                tight,
                TbLook::Tool(s.new_preset_menu_open),
                false,
                |s| {
                    let open = !s.new_preset_menu_open;
                    s.close_all_popovers();
                    s.new_preset_menu_open = open;
                },
            )
            .help(tr("common.newPreset")),
            "anchor/tb-new",
        ))
        .child(
            tb_btn(
                "tb/edit",
                s,
                theme,
                Some("ui-edit"),
                None,
                false,
                tight,
                TbLook::Tool(false),
                save_disabled && !s.client.ext.composite_edit.active,
                |s| {
                    if s.client.ext.composite_edit.active {
                        let cid = s.client.ext.composite_edit.composite_id.clone();
                        crate::ui::designers::open_composite_editor_for_active(s, &cid);
                    } else {
                        open_save_modal(s, false);
                    }
                },
            )
            .help(tr("presets.editPresetDetails")),
        )
        .child(
            tb_btn(
                "tb/save",
                s,
                theme,
                Some("ui-save"),
                save_lbl(tr_upper("common.save")),
                false,
                tight,
                if (s.client.active_preset_dirty && !save_disabled)
                    || (s.client.ext.composite_edit.active && s.client.ext.composite_edit.dirty)
                {
                    TbLook::Unsaved
                } else {
                    TbLook::Tool(false)
                },
                save_disabled && !s.client.ext.composite_edit.active,
                |s| {
                    if s.client.ext.composite_edit.active {
                        let cid = s.client.ext.composite_edit.composite_id.clone();
                        let name = s.client.ext.composite_edit.name.trim().to_string();

                        if !cid.is_empty() && !name.is_empty() {
                            let cat = s.composite_editor.category.clone();
                            let desc = s.composite_editor.desc.text.trim().to_string();
                            s.proto.save_active_as_composite(
                                false,
                                &cid,
                                &name,
                                &cat,
                                &desc,
                                &[],
                                &s.composite_editor.params,
                                &s.composite_editor.resources,
                            );
                        } else {
                            crate::ui::designers::open_composite_editor_for_active(s, &cid);
                        }
                    } else if s.client.active_preset_created {
                        open_save_modal(s, false);
                    } else {
                        s.proto.save_preset(&s.client);
                    }
                },
            )
            .help(tr("common.savePreset2")),
        )
        .child(
            tb_btn(
                "tb/save-as",
                s,
                theme,
                Some("ui-save-as"),
                save_lbl(tr_upper("common.saveAs")),
                false,
                tight,
                if s.client.active_preset_dirty && save_disabled {
                    TbLook::Unsaved
                } else {
                    TbLook::Tool(false)
                },
                s.client.active_preset.is_none(),
                |s| open_save_modal(s, true),
            )
            .help(tr("app.saveAsANewPreset")),
        );

    let history_group = row()
        .center_y()
        .gap(keys.key_gap)
        .child(
            tb_btn(
                "tb/back",
                s,
                theme,
                Some("ui-undo"),
                None,
                false,
                tight,
                TbLook::Tool(false),
                !can_back,
                |s| {
                    if s.client.preset_trail_pos > 0 {
                        let target = s.client.preset_trail_pos - 1;
                        s.request_preset_action(PendingPresetAction::TrailNav(target));
                    }
                },
            )
            .help(tr("app.backToPreviousPreset")),
        )
        .child(
            tb_btn(
                "tb/fwd",
                s,
                theme,
                Some("ui-redo"),
                None,
                false,
                tight,
                TbLook::Tool(false),
                !can_fwd,
                |s| {
                    if s.client.preset_trail_pos + 1 < s.client.preset_trail.len() {
                        let target = s.client.preset_trail_pos + 1;
                        s.request_preset_action(PendingPresetAction::TrailNav(target));
                    }
                },
            )
            .help(tr("app.forwardToNextPreset")),
        );

    let toolbar = row()
        .h(28.0)
        .center_y()
        .gap(keys.group_gap)
        .child(group1)
        .children(vdiv())
        .child(
            tb_btn(
                "tb/random",
                s,
                theme,
                Some("ui-random"),
                None,
                false,
                tight,
                TbLook::Tool(false),
                false,
                |s| s.request_preset_action(PendingPresetAction::RandomPreset),
            )
            .help(tr("app.randomPreset")),
        )
        .children(vdiv())
        .child(history_group)
        .children(vdiv())
        .children(sharing.then(|| {
            tb_btn(
                "tb/publish",
                s,
                theme,
                Some("ui-share"),
                essential_lbl(tr_upper("common.publish")),
                false,
                tight,
                TbLook::Share,
                false,
                |s| {
                    s.close_all_popovers();
                    crate::ui::tones::open_publish_modal(s);
                },
            )
            .help(tr("common.publishPreset"))
        }))
        .children(vdiv().filter(|_| sharing))
        .child(record_anchor(
            tb_btn(
                "tb/more",
                s,
                theme,
                Some("ui-more"),
                None,
                true,
                tight,
                TbLook::Tool(s.preset_extra_menu_open),
                false,
                |s| {
                    let open = !s.preset_extra_menu_open;
                    s.close_all_popovers();
                    s.preset_extra_menu_open = open;
                },
            )
            .help(tr("app.morePresetActions")),
            "anchor/tb-more",
        ));

    let selector_row = row()
        .w_full()
        .h(36.0)
        .center_y()
        .gap(6.0)
        .child(with_midi_learn(
            skinned_button(
                "sel/prev",
                theme,
                &s.assets,
                ButtonLook::Soft,
                Some("ui-prev"),
                None,
                Some(28.0),
                28.0,
                20.0,
                false,
                |s| s.request_preset_action(PendingPresetAction::StepPreset(-1)),
            ),
            "preset.previous".to_string(),
            tr("common.previousPreset").to_string(),
        ))
        .child(
            build_preset_pill(s, theme, 36.0, room.min(800.0) - 84.0 >= BADGE_ROOM)
                .grow(1.0)
                .min_w(0.0),
        )
        .child(with_midi_learn(
            skinned_button(
                "sel/next",
                theme,
                &s.assets,
                ButtonLook::Soft,
                Some("ui-next"),
                None,
                Some(28.0),
                28.0,
                20.0,
                false,
                |s| s.request_preset_action(PendingPresetAction::StepPreset(1)),
            ),
            "preset.next".to_string(),
            tr("common.nextPreset").to_string(),
        ));

    let mut centre = col()
        .grow(1.0)
        .min_w(320.0)
        .max_w(800.0)
        .px(8.0)
        .pt(6.0)
        .pb(6.0)
        .items_center()
        .gap(14.0)
        .child(toolbar)
        .child(selector_row);

    if !s.client.ext.previewing_community_title.is_empty() {
        centre = centre.child(build_community_preview_banner(s, theme, "wide"));
    } else if s.client.ext.preset_archive_session.active {
        let pas = &s.client.ext.preset_archive_session;
        centre = centre.child(
            row()
                .w_full()
                .px(8.0)
                .py(3.0)
                .gap(8.0)
                .center_y()
                .radius(theme.corner(5.0))
                .fill(set_alpha(theme.warning(), 0.15))
                .border(1.0, set_alpha(theme.warning(), 0.45))
                .child(
                    text(tr_args(
                        "app.archiveSessionPresets",
                        &[("archiveName", &pas.archive_name), ("presetCount", &pas.preset_count)],
                    ))
                    .font(theme.ui_font(10.0, 600.0))
                    .color(theme.warning())
                    .truncate()
                    .grow(1.0)
                    .min_w(0.0),
                )
                .child(skinned_button(
                    "ctrl/end-arch",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("app.exitArchive")),
                    None,
                    20.0,
                    9.0,
                    false,
                    |s| {
                        s.proto.end_preset_archive_session();
                    },
                )),
        );
    }

    // Right global group: EQ + DOUBLER + (OUT + 16 px + Output meter & mute)
    let eq_lit = gc.eq_enabled || s.global_eq_open;
    let eq_skin_key = if eq_lit && theme.skin.keys.on.drawn {
        Some((&theme.skin.keys.on, &theme.skin.backdrops.key_on))
    } else if theme.skin.keys.tool.drawn {
        Some((&theme.skin.keys.tool, &theme.skin.backdrops.key_tool))
    } else {
        None
    };
    let eq_radius = if let Some((ks, _)) = eq_skin_key {
        ks.box_.radius.min(6.0)
    } else if theme.skin.keys.plain.drawn {
        theme.skin.keys.plain.box_.radius.min(6.0)
    } else {
        6.0
    };
    let mut eq_btn = el()
        .key("ctrl/eq-edit")
        .role("button")
        .focusable(true)
        .size(48.0, 48.0)
        .center();

    let eq_icon_col = if let Some((ks, bd)) = eq_skin_key {
        eq_btn = apply_control_box(eq_btn, &ks.box_, Some(eq_radius));

        if ks.wall > 0.0 && visible(ks.wall_bottom) {
            eq_btn = eq_btn.child(
                el().pin(Some(0.0), None, Some(0.0), Some(0.0))
                    .h(ks.wall.min(4.0))
                    .radius(eq_radius)
                    .gradient(argb(ks.wall_top), argb(ks.wall_bottom)),
            );

            if ks.wall_edge > 0.0 && visible(ks.wall_edge_colour) {
                eq_btn = eq_btn.child(
                    el().pin(Some(0.0), None, Some(0.0), Some(ks.wall.min(4.0)))
                        .h(ks.wall_edge.min(1.5))
                        .fill(argb(ks.wall_edge_colour)),
                );
            }
        }

        for layer in backdrop_layers(bd, eq_radius, |rel| s.assets.image(rel)) {
            eq_btn = eq_btn.child(layer);
        }

        eq_btn = eq_btn.hover_brightness(1.06);

        if eq_lit {
            theme.accent()
        } else if visible(ks.ink) {
            argb(ks.ink)
        } else {
            theme.text_muted()
        }
    } else {
        eq_btn = eq_btn
            .radius(eq_radius)
            .fill(set_alpha(theme.text(), if eq_lit { 0.12 } else { 0.05 }))
            .border(
                1.0,
                if s.global_eq_open {
                    theme.accent()
                } else {
                    theme.border()
                },
            )
            .hover_fill(set_alpha(theme.text(), 0.12));

        if eq_lit { theme.accent() } else { theme.text_muted() }
    };

    eq_btn = eq_btn
        .cursor(Cursor::Pointer)
        .on_press(|s: &mut AppState| {
            let open = !s.global_eq_open;
            s.close_all_popovers();
            s.global_eq_open = open;

            if open {
                s.proto.watch_spectrum("post", "global_eq");
                s.last_spectrum_watch_key = "post::global_eq".to_string();
            }
        })
        .help(tr("common.eq"))
        .child(icon_el(&s.assets, "ui-eq-bars", 18.0, eq_icon_col));

    if gc.eq_enabled {
        eq_btn = eq_btn.shadow(0.0, 8.0, set_alpha(theme.accent(), 0.65));
    }

    let eq_cell = col()
        .w(48.0)
        .items_center()
        .gap(8.0)
        .child(
            row()
                .h(22.0)
                .center()
                .gap(6.0)
                .child(stack_label(tr("common.eq")))
                .child(mini_toggle_switch("ctrl/eq-on", theme, gc.eq_enabled, |s| {
                    s.client.global_chain.eq_enabled = !s.client.global_chain.eq_enabled;
                    let on = s.client.global_chain.eq_enabled;
                    s.proto.set_global_chain_param("eq.enabled", json!(on));
                })),
        )
        .child(eq_btn);

    let doubler_cell = col()
        .min_w(68.0)
        .items_center()
        .gap(8.0)
        .child(
            row()
                .h(22.0)
                .center()
                .gap(6.0)
                .child(stack_label(tr("common.doubler")))
                .child(mini_toggle_switch("ctrl/doubler-on", theme, gc.doubler_enabled, |s| {
                    s.client.global_chain.doubler_enabled = !s.client.global_chain.doubler_enabled;
                    let on = s.client.global_chain.doubler_enabled;
                    s.proto.set_global_chain_param("doubler.enabled", json!(on));
                })),
        )
        .child(control_bar_knob_editable(
            s,
            "ctrl/doubler-delay",
            theme,
            ((gc.doubler_delay_ms - 0.5) / 49.5).clamp(0.0, 1.0) as f32,
            ((6.0 - 0.5) / 49.5) as f32,
            tr("common.doubler"),
            &format!("{:.2} ms", gc.doubler_delay_ms),
            format!("{:.2}", gc.doubler_delay_ms),
            None,
            !gc.doubler_enabled,
            None,
            |s, norm| {
                let ms = (0.5 + (norm as f64) * 49.5).clamp(0.5, 50.0);
                s.client.global_chain.doubler_delay_ms = ms;
                s.proto.set_global_chain_param("doubler.delay", json!(ms));
            },
            |s, v| {
                let ms = v.clamp(0.5, 50.0);
                s.client.global_chain.doubler_delay_ms = ms;
                s.proto.set_global_chain_param("doubler.delay", json!(ms));
            },
        ));

    let out_knob = col()
        .min_w(46.0)
        .items_center()
        .gap(8.0)
        .child(row().h(22.0).center().child(stack_label(tr("common.out"))))
        .child(with_midi_learn(
            control_bar_knob_editable(
                s,
                "ctrl/out-gain",
                theme,
                ((gc.output_gain_db + 12.0) / 24.0).clamp(0.0, 1.0) as f32,
                0.5,
                tr("common.out"),
                &format!("{:+.1} dB", gc.output_gain_db),
                format!("{:.1}", gc.output_gain_db),
                Some(46.0),
                false,
                None,
                |s, norm| {
                    let db = ((norm as f64) * 24.0 - 12.0).clamp(-12.0, 12.0);
                    s.client.global_chain.output_gain_db = db;
                    s.proto.set_global_chain_param("output.gain", json!(db));
                },
                |s, v| {
                    let db = v.clamp(-12.0, 12.0);
                    s.client.global_chain.output_gain_db = db;
                    s.proto.set_global_chain_param("output.gain", json!(db));
                },
            ),
            "global.outputTrim".to_string(),
            tr("app.globalOutputTrim").to_string(),
        ));

    let mute_coral = argb(0xFFF08A65);
    let out_mute_btn = pill_btn_base("ctrl/mute", 18.0, 14.0, s.client.output_muted, mute_coral)
        .help(tr("common.muteOutput"))
        .on_press(|s: &mut AppState| {
            let m = !s.client.output_muted;
            s.proto.set_output_muted(&mut s.client, m);
        })
        .child(icon_el(
            &s.assets,
            if s.client.output_muted {
                "ui-out-muted"
            } else {
                "ui-out-speaker"
            },
            10.0,
            if s.client.output_muted {
                mute_coral
            } else {
                theme.text_secondary()
            },
        ));

    let out_status_btn = record_anchor(
        pill_btn_base(
            "ctrl/out-status",
            18.0,
            10.0,
            s.output_status_flyout_open,
            theme.accent(),
        )
        .help(tr("common.outputStatus"))
        .on_press(|s: &mut AppState| {
            let open = !s.output_status_flyout_open;
            s.close_all_popovers();
            s.output_status_flyout_open = open;

            if open && output_status_shows_loudness(&output_status_shown_items(s)) {
                s.proto.watch_loudness("output", "");
            }
        })
        .child(icon_el(&s.assets, "ui-chevron-down", 9.0, theme.text_secondary())),
        "anchor/out-status",
    );

    let out_meter = col()
        .w(meter_col_w)
        .mt(2.0)
        .items_center()
        .gap(4.0)
        .child(meter_readout("ctrl/out-readout", theme, s, |t| t.output, meter_col_w))
        .child(level_meter("ctrl/out-meter", theme, s, |t| t.output, 54.0))
        .child(col().items_center().gap(2.0).child(out_mute_btn).child(out_status_btn));

    let out_pair = row().items_start().gap(16.0).child(out_knob).child(out_meter);

    let right_group = row()
        .items_start()
        .gap(cell_gap)
        .on_layout_tx(measured(1))
        .child(eq_cell)
        .child(doubler_cell)
        .child(out_pair);

    let has_centre_banner =
        !s.client.ext.previewing_community_title.is_empty() || s.client.ext.preset_archive_session.active;
    let bar_h = if has_centre_banner { 164.0 } else { 134.0 };
    let bar_body = col()
        .w_full()
        .h(bar_h)
        .child(row().w_full().h(13.0).child(fold_btn))
        .child(
            row()
                .w_full()
                .grow(1.0)
                .px(outer_pad)
                .pt(10.0)
                .pb(10.0)
                .items_start()
                .justify_between()
                .gap(col_gap)
                .child(left_group)
                .child(centre)
                .child(right_group),
        );

    dressed(
        theme,
        &s.assets,
        theme.tertiary(),
        &theme.skin.backdrops.control_bar,
        0.0,
        bar_body,
    )
    .w_full()
    .h(bar_h)
}

/// Skinned preset selector pill (using `presetDisplay` DisplaySkin — e.g., LCD screen in Studio 2003, warm amber glow in Studio 1973, sleek dark pill in Dark).
pub fn build_preset_pill(s: &AppState, theme: &Theme, h: f32, badges: bool) -> El {
    let title = s.client.preset_title();
    let pid = s.client.active_preset_id.clone();
    let fav = s.client.favorite_preset_ids.contains(&pid);
    let source = s
        .client
        .find_preset_summary(&pid)
        .map(|p| p.source.as_str())
        .unwrap_or("factory");
    let badge_base = if s.client.active_preset_created {
        tr("common.new")
    } else {
        match source {
            "factory" => tr("common.factory"),
            "user" => tr("common.user"),
            "archive" => tr("common.archive"),
            "imported" => tr("common.imported2"),
            _ => "",
        }
    };
    let badge_text = if s.client.active_preset_dirty {
        if badge_base.is_empty() {
            tr("app.unsaved").to_string()
        } else {
            tr_args("app.unsaved2", &[("badge", &badge_base)])
        }
    } else {
        badge_base.to_string()
    };

    let disp = &theme.skin.preset_display;
    let text_col = if disp.face.drawn && visible(disp.text.colour) {
        argb(disp.text.colour)
    } else {
        theme.text()
    };

    let mut pill = row()
        .key("preset/pill")
        .h(h)
        .pl(4.0)
        .pr(8.0)
        .py(2.0)
        .gap(0.0)
        .center_y()
        .cursor(Cursor::Pointer)
        .on_press(|s: &mut AppState| {
            let open = !s.preset_chooser_open;
            s.close_all_popovers();
            s.preset_chooser_open = open;
        });

    if disp.face.drawn {
        let r = disp.face.box_.radius.min(h * 0.5);
        pill = apply_control_box(pill, &disp.face.box_, Some(r));

        for layer in backdrop_layers(&theme.skin.backdrops.preset_display, r, |rel| s.assets.image(rel)) {
            pill = pill.child(layer);
        }
    } else {
        pill = pill
            .radius(theme.corner(10.0))
            .fill(theme.input())
            .border(
                1.0,
                if s.client.active_preset_dirty {
                    set_alpha(theme.accent(), 0.45)
                } else {
                    set_alpha(theme.text(), 0.06)
                },
            )
            .hover_border(set_alpha(theme.text(), 0.14));
    }

    let pid_for_fav = pid.clone();
    let heart = el()
        .key("preset/fav")
        .size(32.0, (h - 4.0).max(20.0))
        .center()
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut AppState| {
            s.proto.set_preset_favorite(&mut s.client, &pid_for_fav, !fav);
        })
        .child(icon_el(
            &s.assets,
            if fav { "ui-heart-filled" } else { "ui-heart" },
            15.0,
            if fav {
                theme.preset_favorite()
            } else {
                set_alpha(text_col, 0.7)
            },
        ));

    let name_font = if disp.face.drawn {
        let mut st = theme.control_text_style(&disp.text);
        st.size = 11.0;
        st
    } else {
        theme.ui_font(11.0, 700.0).tracking(0.55)
    };
    let name_el = text(title)
        .px(10.0)
        .font(name_font)
        .color(text_col)
        .truncate()
        .grow(1.0)
        .min_w(0.0);

    pill = pill.child(heart).child(name_el);

    if badges && !badge_text.is_empty() {
        let badge_r = if disp.face.drawn {
            disp.face.box_.radius.min(3.0)
        } else {
            4.0
        };
        pill = pill.child(
            el().px(7.0)
                .py(2.0)
                .radius(badge_r)
                .fill(if disp.face.drawn {
                    set_alpha(text_col, 0.10)
                } else {
                    set_alpha(theme.text(), 0.06)
                })
                .child(text(&badge_text).font(theme.ui_font(9.0, 700.0).tracking(0.54)).color(
                    if s.client.active_preset_dirty {
                        theme.accent()
                    } else {
                        set_alpha(text_col, 0.62)
                    },
                )),
        );
    }

    pill.help(tr("app.openPresetLibrary")).help_keys(["Ctrl", "O"])
}

#[derive(Clone, Copy, PartialEq)]
enum TbLook {
    /// `.preset-action-btn`: uses `theme.skin.keys.tool` when drawn, else flat until hover (tinted while menu open).
    Tool(bool),
    /// The unsaved Save (`.preset-action-btn-unsaved`).
    Unsaved,
    /// Publish (`.preset-action-btn-primary`): uses `theme.skin.keys.primary` when drawn, else accent-tinted.
    Share,
}

/// A WebView preset-toolbar button (`preset-library/toolbar.css`): 28 px tall, 12 px icon,
/// optional uppercase 10 px bold label and optional 9 px menu caret.
#[inline]
#[allow(clippy::too_many_arguments)]
fn tb_btn<F>(
    key: &str,
    s: &AppState,
    theme: &Theme,
    icon: Option<&str>,
    label: Option<&str>,
    chevron: bool,
    tight: bool,
    look: TbLook,
    disabled: bool,
    on_click: F,
) -> El
where
    F: Fn(&mut AppState) + 'static,
{
    let face = tb_btn_face(key, s, theme, icon, label, chevron, tight, look, disabled);

    if disabled { face } else { face.on_press(on_click) }
}

#[allow(clippy::too_many_arguments)]
fn tb_btn_face(
    key: &str,
    s: &AppState,
    theme: &Theme,
    icon: Option<&str>,
    label: Option<&str>,
    chevron: bool,
    tight: bool,
    look: TbLook,
    disabled: bool,
) -> El {
    let size = if tight { PresetKeys::KEY[1] } else { PresetKeys::KEY[0] };
    let menu = if tight {
        PresetKeys::MENU[1]
    } else {
        PresetKeys::MENU[0]
    };

    let skin_key = match look {
        TbLook::Tool(true) if theme.skin.keys.on.drawn => Some((&theme.skin.keys.on, &theme.skin.backdrops.key_on)),
        TbLook::Tool(_) if theme.skin.keys.tool.drawn => Some((&theme.skin.keys.tool, &theme.skin.backdrops.key_tool)),
        TbLook::Share if theme.skin.keys.primary.drawn => {
            Some((&theme.skin.keys.primary, &theme.skin.backdrops.key_primary))
        }
        _ => None,
    };

    let ink = match look {
        TbLook::Unsaved => theme.preset_unsaved_ink(),
        TbLook::Share => match skin_key {
            Some((ks, _)) if visible(ks.ink) => argb(ks.ink),
            _ => theme.text(),
        },
        TbLook::Tool(_) => match skin_key {
            Some((ks, _)) if visible(ks.ink) => argb(ks.ink),
            _ => theme.text(),
        },
    };

    let mut b = row()
        .key(key)
        .role("button")
        .h(28.0)
        .gap(if chevron { 3.0 } else { 5.0 })
        .center();

    if label.is_some() {
        b = b.px(8.0);
    } else if chevron {
        b = b.min_w(menu).pl(7.0).pr(5.0);
    } else {
        b = b.w(size);
    }

    if let Some((ks, bd)) = skin_key {
        let r = ks.box_.radius.min(14.0);
        b = apply_control_box(b, &ks.box_, Some(r));

        if ks.wall > 0.0 && visible(ks.wall_bottom) {
            b = b.child(
                el().pin(Some(0.0), None, Some(0.0), Some(0.0))
                    .h(ks.wall.min(4.0))
                    .radius(r)
                    .gradient(argb(ks.wall_top), argb(ks.wall_bottom)),
            );

            if ks.wall_edge > 0.0 && visible(ks.wall_edge_colour) {
                b = b.child(
                    el().pin(Some(0.0), None, Some(0.0), Some(ks.wall.min(4.0)))
                        .h(ks.wall_edge.min(1.5))
                        .fill(argb(ks.wall_edge_colour)),
                );
            }
        }

        for layer in backdrop_layers(bd, r, |rel| s.assets.image(rel)) {
            b = b.child(layer);
        }

        if matches!(look, TbLook::Share) {
            b = b.hover_brightness(1.08);
        } else {
            b = b.hover_fill(set_alpha(theme.text(), 0.12));
        }
    } else {
        match look {
            TbLook::Tool(true) => {
                b = b
                    .radius(8.0)
                    .fill(set_alpha(theme.text(), 0.12))
                    .hover_fill(set_alpha(theme.text(), 0.16));
            }
            TbLook::Tool(false) => {
                b = b
                    .radius(8.0)
                    .fill(Color::TRANSPARENT)
                    .hover_fill(set_alpha(theme.text(), 0.12));
            }
            TbLook::Unsaved => {
                b = b
                    .radius(8.0)
                    .fill(set_alpha(theme.preset_unsaved_border(), 0.18))
                    .border(1.0, set_alpha(theme.preset_unsaved_border(), 0.38))
                    .hover_fill(set_alpha(theme.preset_unsaved_border(), 0.28));
            }
            TbLook::Share => {
                b = b
                    .radius(8.0)
                    .fill(set_alpha(theme.accent(), 0.14))
                    .border(1.0, set_alpha(theme.accent(), 0.64))
                    .hover_fill(set_alpha(theme.accent(), 0.22));
            }
        }
    }

    if let Some(ic) = icon {
        b = b.child(icon_el(&s.assets, ic, 12.0, ink));
    }

    if let Some(l) = label {
        b = b.child(text(l).font(theme.ui_font(10.0, 700.0).tracking(0.6)).color(ink));
    }

    if chevron {
        b = b.child(icon_el(&s.assets, "ui-caret", 9.0, set_alpha(ink, 0.7)));
    }

    if disabled {
        b.opacity(0.35).disabled(true).focusable(false)
    } else {
        b.focusable(true).cursor(Cursor::Pointer)
    }
}

/// The peak readout over a control-bar meter (`-∞ dB` in silence).
/// Fixed-width box so live telemetry changes never shift the control bar layout.
fn meter_readout(key: &str, theme: &Theme, s: &AppState, pick: fn(&TelemetryState) -> LevelReading, width: f32) -> El {
    let label = s.live_levels.text(key, &s.client.telemetry, move |t| {
        let r = pick(t);
        let peak_db = if r.peak_hold_at.is_some() {
            r.peak_hold_db
        } else {
            r.peak_db
        };

        if !peak_db.is_finite() || peak_db <= -60.0 {
            "-∞ dB".to_string()
        } else {
            let rounded = peak_db.round() as i32;

            if rounded > 0 {
                format!("+{rounded} dB")
            } else {
                format!("{rounded} dB")
            }
        }
    });
    text(&*label.get())
        .key(key)
        .w(width)
        .h(10.0)
        .align(Align::Center)
        .font(theme.ui_font(9.0, 500.0))
        .color(if theme.id() == "studio-1973" {
            theme.text()
        } else {
            theme.text_muted()
        })
        .live_text(&label)
}

/// Compact Controls popover sheet (opened by the `CONTROLS` button in compact mode).
pub fn build_controls_sheet_overlay(s: &AppState, theme: &Theme) -> El {
    let gc = &s.client.global_chain;
    let card_w = s.fit_w(540.0);
    let card = col()
        .key("controls-sheet/card")
        .w(card_w)
        .max_h(s.dialog_room())
        .scroll(ScrollSpec::default())
        .padding(18.0)
        .gap(14.0)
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
                    text(tr("app.globalControls"))
                        .font(theme.title_font(14.0))
                        .color(theme.modal_text()),
                )
                .child(spacer())
                .child(skinned_button(
                    "controls-sheet/close",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-close"),
                    None,
                    Some(26.0),
                    26.0,
                    14.0,
                    false,
                    |s| s.controls_sheet_open = false,
                )),
        )
        .child({
            let pick_raw_in: fn(&TelemetryState) -> LevelReading =
                |t| if t.has_raw_input { t.raw_input } else { t.input };
            row()
                .w_full()
                .justify_around()
                .center_y()
                .gap(10.0)
                .flex_wrap()
                .child(
                    col()
                        .items_center()
                        .gap(3.0)
                        .child(meter_readout("sheet/in-readout", theme, s, pick_raw_in, 50.0))
                        .child(level_meter("sheet/in-meter", theme, s, pick_raw_in, 54.0)),
                )
                .child(with_midi_learn(
                    rotary_knob_editable(
                        s,
                        "sheet/in",
                        theme,
                        36.0,
                        ((gc.input_gain_db + 12.0) / 24.0).clamp(0.0, 1.0) as f32,
                        0.5,
                        tr("common.in"),
                        &format!("{:+.1} dB", gc.input_gain_db),
                        format!("{:.1}", gc.input_gain_db),
                        None,
                        |s, norm| {
                            let db = ((norm as f64) * 24.0 - 12.0).clamp(-12.0, 12.0);
                            s.client.global_chain.input_gain_db = db;
                            s.proto.set_global_chain_param("input.gain", json!(db));
                        },
                        |s, v| {
                            let db = v.clamp(-12.0, 12.0);
                            s.client.global_chain.input_gain_db = db;
                            s.proto.set_global_chain_param("input.gain", json!(db));
                        },
                    ),
                    "global.inputTrim".to_string(),
                    tr("app.globalInputTrim").to_string(),
                ))
                .child(
                    col()
                        .items_center()
                        .gap(6.0)
                        .child(
                            rotary_knob_editable(
                                s,
                                "sheet/gate",
                                theme,
                                36.0,
                                ((gc.gate_threshold_db + 80.0) / 80.0).clamp(0.0, 1.0) as f32,
                                0.25,
                                tr("common.gate"),
                                &format!("{:.0} dB", gc.gate_threshold_db),
                                format!("{:.0}", gc.gate_threshold_db),
                                None,
                                |s, norm| {
                                    let db = ((norm as f64) * 80.0 - 80.0).clamp(-80.0, 0.0);
                                    s.client.global_chain.gate_threshold_db = db;
                                    s.proto.set_global_chain_param("gate.threshold", json!(db));
                                },
                                |s, v| {
                                    let db = v.clamp(-80.0, 0.0);
                                    s.client.global_chain.gate_threshold_db = db;
                                    s.proto.set_global_chain_param("gate.threshold", json!(db));
                                },
                            )
                            .opacity(if gc.gate_enabled { 1.0 } else { 0.48 }),
                        )
                        .child(mini_toggle_switch("sheet/gate-on", theme, gc.gate_enabled, |s| {
                            s.client.global_chain.gate_enabled = !s.client.global_chain.gate_enabled;
                            let on = s.client.global_chain.gate_enabled;
                            s.proto.set_global_chain_param("gate.enabled", json!(on));
                        })),
                )
                .child(rotary_knob_editable(
                    s,
                    "sheet/transpose",
                    theme,
                    36.0,
                    ((gc.transpose_semitones + 12.0) / 24.0).clamp(0.0, 1.0) as f32,
                    0.5,
                    tr("common.transpose"),
                    &format!("{:+.0} st", gc.transpose_semitones),
                    format!("{:.0}", gc.transpose_semitones),
                    None,
                    |s, norm| {
                        let st = ((norm as f64) * 24.0 - 12.0).round().clamp(-12.0, 12.0);
                        s.client.global_chain.transpose_semitones = st;
                        s.proto.set_global_chain_param("transpose.semitones", json!(st as i32));
                        s.proto
                            .set_global_chain_param("transpose.enabled", json!(st.abs() > 0.1));
                    },
                    |s, v| {
                        let st = v.round().clamp(-12.0, 12.0);
                        s.client.global_chain.transpose_semitones = st;
                        s.proto.set_global_chain_param("transpose.semitones", json!(st as i32));
                        s.proto
                            .set_global_chain_param("transpose.enabled", json!(st.abs() > 0.1));
                    },
                ))
                .child(
                    col()
                        .items_center()
                        .gap(6.0)
                        .child(
                            rotary_knob_editable(
                                s,
                                "sheet/doubler",
                                theme,
                                36.0,
                                ((gc.doubler_delay_ms - 0.5) / 49.5).clamp(0.0, 1.0) as f32,
                                ((6.0 - 0.5) / 49.5) as f32,
                                tr("common.doubler"),
                                &format!("{:.2} ms", gc.doubler_delay_ms),
                                format!("{:.2}", gc.doubler_delay_ms),
                                None,
                                |s, norm| {
                                    let ms = (0.5 + (norm as f64) * 49.5).clamp(0.5, 50.0);
                                    s.client.global_chain.doubler_delay_ms = ms;
                                    s.proto.set_global_chain_param("doubler.delay", json!(ms));
                                },
                                |s, v| {
                                    let ms = v.clamp(0.5, 50.0);
                                    s.client.global_chain.doubler_delay_ms = ms;
                                    s.proto.set_global_chain_param("doubler.delay", json!(ms));
                                },
                            )
                            .opacity(if gc.doubler_enabled { 1.0 } else { 0.48 }),
                        )
                        .child(mini_toggle_switch("sheet/doubler-on", theme, gc.doubler_enabled, |s| {
                            s.client.global_chain.doubler_enabled = !s.client.global_chain.doubler_enabled;
                            let on = s.client.global_chain.doubler_enabled;
                            s.proto.set_global_chain_param("doubler.enabled", json!(on));
                        })),
                )
                .child(with_midi_learn(
                    rotary_knob_editable(
                        s,
                        "sheet/out",
                        theme,
                        36.0,
                        ((gc.output_gain_db + 12.0) / 24.0).clamp(0.0, 1.0) as f32,
                        0.5,
                        tr("common.out"),
                        &format!("{:+.1} dB", gc.output_gain_db),
                        format!("{:.1}", gc.output_gain_db),
                        None,
                        |s, norm| {
                            let db = ((norm as f64) * 24.0 - 12.0).clamp(-12.0, 12.0);
                            s.client.global_chain.output_gain_db = db;
                            s.proto.set_global_chain_param("output.gain", json!(db));
                        },
                        |s, v| {
                            let db = v.clamp(-12.0, 12.0);
                            s.client.global_chain.output_gain_db = db;
                            s.proto.set_global_chain_param("output.gain", json!(db));
                        },
                    ),
                    "global.outputTrim".to_string(),
                    tr("app.globalOutputTrim").to_string(),
                ))
                .child(
                    col()
                        .items_center()
                        .gap(3.0)
                        .child(meter_readout("sheet/out-readout", theme, s, |t| t.output, 50.0))
                        .child(level_meter("sheet/out-meter", theme, s, |t| t.output, 54.0)),
                )
        })
        .child(
            row()
                .w_full()
                .gap(8.0)
                .flex_wrap()
                .child(skinned_button(
                    "sheet/in-mode",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("app.inputMode")),
                    None,
                    26.0,
                    10.5,
                    false,
                    |s| {
                        s.controls_sheet_open = false;
                        s.input_mode_flyout_open = true;
                    },
                ))
                .child(skinned_button(
                    "sheet/in-lvl",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("app.inputLevelling")),
                    None,
                    26.0,
                    10.5,
                    false,
                    |s| {
                        s.controls_sheet_open = false;
                        s.input_levelling_flyout_open = true;
                    },
                ))
                .child(skinned_button(
                    "sheet/gate-cfg",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("app.gateLearn")),
                    None,
                    26.0,
                    10.5,
                    false,
                    |s| {
                        s.controls_sheet_open = false;
                        s.gate_settings_flyout_open = true;
                    },
                ))
                .child(skinned_button(
                    "sheet/eq",
                    theme,
                    &s.assets,
                    if gc.eq_enabled {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    None,
                    Some(tr("app.4BandEq")),
                    None,
                    26.0,
                    10.5,
                    false,
                    |s| {
                        s.controls_sheet_open = false;
                        s.global_eq_open = true;
                        s.proto.watch_spectrum("post", "global_eq");
                        s.last_spectrum_watch_key = "post::global_eq".to_string();
                    },
                ))
                .child(skinned_button(
                    "sheet/out-status",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("app.outputStatus")),
                    None,
                    26.0,
                    10.5,
                    false,
                    |s| {
                        s.controls_sheet_open = false;
                        s.output_status_flyout_open = true;
                        let items = output_status_shown_items(s);

                        if output_status_shows_loudness(&items) {
                            s.proto.watch_loudness("output", "");
                        }
                    },
                ))
                .child(spacer())
                .child(skinned_button(
                    "sheet/mute",
                    theme,
                    &s.assets,
                    if s.client.output_muted {
                        ButtonLook::Unsaved
                    } else {
                        ButtonLook::Edged
                    },
                    Some(if s.client.output_muted {
                        "ui-out-muted"
                    } else {
                        "ui-out-speaker"
                    }),
                    Some(if s.client.output_muted {
                        tr("common.muted")
                    } else {
                        tr("common.mute")
                    }),
                    None,
                    26.0,
                    10.5,
                    false,
                    |s| {
                        let m = !s.client.output_muted;
                        s.proto.set_output_muted(&mut s.client, m);
                    },
                )),
        );

    el().key("controls-sheet/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0xB3000000))
        .on_press(|s: &mut AppState| s.controls_sheet_open = false)
        .child(card)
}

/// Global 4-band EQ modal dialog (live interactive EQ plot + full Freq / Gain / Q / Reset controls wired to `setGlobalChainParam`).
pub fn build_global_eq_overlay(s: &AppState, theme: &Theme) -> El {
    type EqBandSpec<'a> = (&'a str, &'a str, &'a str, &'a str, f64, f64, f64, f64);
    let gc = &s.client.global_chain;
    let specs: [EqBandSpec<'_>; 4] = [
        (
            tr("common.low"),
            "eq.lowGain",
            "eq.lowFreq",
            "eq.lowQ",
            20.0,
            500.0,
            100.0,
            0.707,
        ),
        (
            tr("common.lowMid2"),
            "eq.lowMidGain",
            "eq.lowMidFreq",
            "eq.lowMidQ",
            100.0,
            2000.0,
            400.0,
            1.0,
        ),
        (
            tr("common.highMid2"),
            "eq.highMidGain",
            "eq.highMidFreq",
            "eq.highMidQ",
            500.0,
            8000.0,
            2000.0,
            1.0,
        ),
        (
            tr("common.high"),
            "eq.highGain",
            "eq.highFreq",
            "eq.highQ",
            2000.0,
            16000.0,
            8000.0,
            0.707,
        ),
    ];
    let card_w = s.fit_w(920.0);
    let narrow = s.is_narrow();
    let mut bands_row = row().w_full().justify_around().gap(8.0);

    if card_w < 860.0 {
        bands_row = bands_row.flex_wrap();
    }

    for (idx, band) in gc.eq_bands.iter().enumerate() {
        let (lbl, gk, fk, qk, fmin, fmax, fdef, qdef) = specs[idx];
        let f_norm = ((band.freq_hz.max(fmin) / fmin).ln() / (fmax / fmin).ln()).clamp(0.0, 1.0) as f32;
        let f_def_norm = ((fdef / fmin).ln() / (fmax / fmin).ln()).clamp(0.0, 1.0) as f32;
        let q_norm = ((band.q - 0.1) / 9.9).clamp(0.0, 1.0) as f32;
        let q_def_norm = ((qdef - 0.1) / 9.9).clamp(0.0, 1.0) as f32;
        let freq_txt = if band.freq_hz >= 1000.0 {
            format!("{:.1}kHz", band.freq_hz / 1000.0)
        } else {
            tr_args("app.hz", &[("freqHz", &format!("{:.0}", band.freq_hz))])
        };
        let knobs = row()
            .gap(8.0)
            .justify_center()
            .child(rotary_knob_editable(
                s,
                &format!("geq/gain/{idx}"),
                theme,
                34.0,
                ((band.gain_db + 12.0) / 24.0).clamp(0.0, 1.0) as f32,
                0.5,
                tr("common.gain"),
                &format!("{:+.1}dB", band.gain_db),
                format!("{:.1}", band.gain_db),
                None,
                move |s, norm| {
                    let g = (norm as f64) * 24.0 - 12.0;
                    s.client.global_chain.eq_bands[idx].gain_db = g;
                    s.proto.set_global_chain_param(gk, json!(g));
                },
                move |s, v| {
                    let g = v.clamp(-12.0, 12.0);
                    s.client.global_chain.eq_bands[idx].gain_db = g;
                    s.proto.set_global_chain_param(gk, json!(g));
                },
            ))
            .child(rotary_knob_editable(
                s,
                &format!("geq/freq/{idx}"),
                theme,
                28.0,
                f_norm,
                f_def_norm,
                tr("common.freq"),
                &freq_txt,
                format!("{:.0}", band.freq_hz),
                None,
                move |s, norm| {
                    let hz = fmin * (fmax / fmin).powf(norm as f64);
                    s.client.global_chain.eq_bands[idx].freq_hz = hz;
                    s.proto.set_global_chain_param(fk, json!(hz));
                },
                move |s, v| {
                    let hz = v.clamp(fmin, fmax);
                    s.client.global_chain.eq_bands[idx].freq_hz = hz;
                    s.proto.set_global_chain_param(fk, json!(hz));
                },
            ))
            .child(rotary_knob_editable(
                s,
                &format!("geq/q/{idx}"),
                theme,
                26.0,
                q_norm,
                q_def_norm,
                "Q",
                &format!("{:.2}", band.q),
                format!("{:.2}", band.q),
                None,
                move |s, norm| {
                    let q = 0.1 + (norm as f64) * 9.9;
                    s.client.global_chain.eq_bands[idx].q = q;
                    s.proto.set_global_chain_param(qk, json!(q));
                },
                move |s, v| {
                    let q = v.clamp(0.1, 10.0);
                    s.client.global_chain.eq_bands[idx].q = q;
                    s.proto.set_global_chain_param(qk, json!(q));
                },
            ));
        let mut head = row().w_full().h(28.0).center_y().justify_center().gap(8.0).child(
            text(lbl.to_uppercase())
                .font(theme.ui_font(10.5, 700.0).tracking(0.8))
                .color(theme.text_secondary()),
        );

        if idx == 0 || idx == 3 {
            let is_low = idx == 0;
            let shape_val = if is_low { gc.eq_low_shape } else { gc.eq_high_shape };
            let shape_key = if is_low { "eq.lowShape" } else { "eq.highShape" };
            // The engine has two shapes, 0 Shelf and 1 Bell (GlobalChainEditor::SetEQBandShape
            // rounds anything else); a dropdown as the WebView's.
            head = head.child(dropdown(
                &format!("geq/shape/{idx}"),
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
                move |s, i| {
                    let next = if i == 1 { 1 } else { 0 };

                    if is_low {
                        s.client.global_chain.eq_low_shape = next;
                    } else {
                        s.client.global_chain.eq_high_shape = next;
                    }

                    s.proto.set_global_chain_param(shape_key, json!(next));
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
            .opacity(if gc.eq_enabled { 1.0 } else { 0.55 })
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
        .key("geq/card")
        .w(card_w)
        .max_h(s.dialog_room())
        .scroll(ScrollSpec::default())
        .padding(18.0)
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
                .gap(10.0)
                .child(
                    text(tr("common.globalEq"))
                        .font(theme.title_font(15.0))
                        .color(theme.modal_text()),
                )
                .child(spacer())
                .child(skinned_button(
                    "geq/reset",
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
                        let defaults = [
                            ("eq.lowGain", "eq.lowFreq", "eq.lowQ", 100.0, 0.707),
                            ("eq.lowMidGain", "eq.lowMidFreq", "eq.lowMidQ", 400.0, 1.0),
                            ("eq.highMidGain", "eq.highMidFreq", "eq.highMidQ", 2000.0, 1.0),
                            ("eq.highGain", "eq.highFreq", "eq.highQ", 8000.0, 0.707),
                        ];

                        for (i, (gk, fk, qk, f, q)) in defaults.iter().enumerate() {
                            s.client.global_chain.eq_bands[i].gain_db = 0.0;
                            s.client.global_chain.eq_bands[i].freq_hz = *f;
                            s.client.global_chain.eq_bands[i].q = *q;
                            s.proto.set_global_chain_param(gk, json!(0.0));
                            s.proto.set_global_chain_param(fk, json!(*f));
                            s.proto.set_global_chain_param(qk, json!(*q));
                        }

                        s.client.global_chain.eq_low_shape = 0;
                        s.client.global_chain.eq_high_shape = 0;
                        s.proto.set_global_chain_param("eq.lowShape", json!(0));
                        s.proto.set_global_chain_param("eq.highShape", json!(0));
                    },
                ))
                .child(toggle_switch("geq/on", theme, gc.eq_enabled, true, |s| {
                    s.client.global_chain.eq_enabled = !s.client.global_chain.eq_enabled;
                    let on = s.client.global_chain.eq_enabled;
                    s.proto.set_global_chain_param("eq.enabled", json!(on));
                }))
                .child(skinned_button(
                    "geq/close",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-close"),
                    None,
                    Some(26.0),
                    26.0,
                    14.0,
                    false,
                    |s| s.global_eq_open = false,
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
                .child(plots::build_global_eq_plot(s, theme)),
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

    el().key("geq/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0xB3000000))
        .on_press(|s: &mut AppState| s.global_eq_open = false)
        .child(card)
}

fn find_folder_for_preset(folders: &[crate::model_ext::PresetFolder], pid: &str) -> String {
    for f in folders {
        if f.preset_ids.iter().any(|p| p == pid) {
            return f.id.clone();
        }

        let child = find_folder_for_preset(&f.children, pid);

        if !child.is_empty() {
            return child;
        }
    }

    String::new()
}

pub fn open_save_modal(s: &mut AppState, save_as: bool) {
    let pending_after = s.after_save_action.take();
    s.close_all_popovers();
    s.after_save_action = pending_after;
    s.save_preset_as_mode = save_as;
    s.save_preset_tab = crate::app_state::SavePresetTab::Details;
    s.save_preset_folder_open = false;
    s.save_preset_designed_peak = s.client.active_preset.as_ref().and_then(|p| p.designed_peak_input_dbfs);

    if let Some(p) = &s.client.active_preset {
        let name = p.name.clone();
        let tag_list: Vec<String> = if !p.tags.is_empty() {
            p.tags.clone()
        } else {
            s.client
                .find_preset_summary(&p.id)
                .map(|sum| sum.tags.clone())
                .unwrap_or_default()
        };
        s.save_preset_name = crate::text_field::TextEdit::new(&name);
        let cat = if p.category.trim().is_empty() || (save_as && p.category.trim().eq_ignore_ascii_case("factory")) {
            tr("common.user")
        } else {
            p.category.as_str()
        };
        s.save_preset_category = crate::text_field::TextEdit::new(cat);
        s.save_preset_desc = crate::text_field::TextEdit::new(&p.description);
        s.save_preset_tags = crate::text_field::TextEdit::new("");
        s.save_preset_selected_tags = tag_list
            .into_iter()
            .map(|t| t.trim().to_lowercase())
            .filter(|t| !t.is_empty())
            .collect();
        let mut fid = find_folder_for_preset(&s.client.ext.preset_folders, &p.id);

        if fid.is_empty() {
            let active_f = s.client.ext.active_folder_id.as_str();

            if !active_f.is_empty() && !active_f.starts_with("__") {
                fid = active_f.to_string();
            }
        }

        s.save_preset_folder_id = fid;
    }

    s.save_preset_modal_open = true;
    s.pending_focus_key = Some("sp/name-input".to_string());
}

/// `New ▾` dropdown menu (`Empty Preset`, `Basic Signal Chain`).
pub fn build_new_preset_menu_overlay(s: &AppState, theme: &Theme) -> El {
    let item = |key: &str, title: &str, sub: &str, cfg: &'static str| {
        col()
            .key(key)
            .role("button")
            .focusable(true)
            .w_full()
            .px(10.0)
            .py(7.0)
            .gap(2.0)
            .radius(6.0)
            .hover_fill(set_alpha(theme.modal_text(), 0.08))
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                s.new_preset_menu_open = false;
                s.request_preset_action(PendingPresetAction::NewPreset(cfg.to_string()));
            })
            .child(text(title).font(theme.ui_font(12.0, 600.0)).color(theme.modal_text()))
            .child(
                text(sub)
                    .font(theme.ui_font(10.0, 400.0))
                    .color(theme.modal_text_muted()),
            )
    };
    let card = col()
        .key("new-preset-menu/card")
        .w(s.fit_w(230.0))
        .max_h(s.dialog_room())
        .scroll(ScrollSpec::default())
        .padding(6.0)
        .gap(2.0)
        .radius(8.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(10.0, 26.0, argb(0x88000000))
        .on_press(|_: &mut AppState| {})
        .child(item(
            "np/empty",
            tr("common.emptyPreset"),
            tr("app.cleanInputOutputChain"),
            "empty",
        ))
        .child(item(
            "np/basic",
            tr("app.basicSignalChain"),
            tr("app.starterAmpCabinetRig"),
            "basic",
        ));

    let x = ((s.viewport[0] - 230.0) * 0.5 - 120.0).max(16.0);
    let (ax, ay) = anchored_popover_pos(s, "anchor/tb-new", 230.0, 140.0, false, x, 86.0);
    el().key("new-preset-menu/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(|s: &mut AppState| s.new_preset_menu_open = false)
        .child(card.absolute(ax, ay))
}

/// `⋯` Extra Preset Actions dropdown (`Save As`, `Export preset`, `Import preset`, `Delete preset`).
pub fn build_preset_extra_menu_overlay(s: &AppState, theme: &Theme) -> El {
    let is_factory = s
        .client
        .find_preset_summary(&s.client.active_preset_id)
        .is_some_and(|p| p.source == "factory")
        && !s.client.ext.feature_enabled("factoryPresetArchives");

    let item =
        |key: &str, icon: &str, label: &str, danger: bool, disabled: bool, on_click: Box<dyn Fn(&mut AppState)>| {
            let ink = if disabled {
                theme.modal_text_muted()
            } else if danger {
                theme.error()
            } else {
                theme.modal_text()
            };
            let mut r = row()
                .key(key)
                .w_full()
                .h(30.0)
                .px(10.0)
                .gap(8.0)
                .center_y()
                .radius(5.0)
                .child(icon_el(&s.assets, icon, 13.0, ink))
                .child(text(label).font(theme.ui_font(11.5, 500.0)).color(ink));

            if !disabled {
                r = r
                    .hover_fill(set_alpha(theme.modal_text(), 0.08))
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| {
                        on_click(s);
                        s.preset_extra_menu_open = false;
                    });
            }

            r
        };

    let mut card = col()
        .key("preset-extra/card")
        .w(s.fit_w(218.0))
        .max_h(s.dialog_room())
        .scroll(ScrollSpec::default())
        .padding(6.0)
        .gap(2.0)
        .radius(8.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(10.0, 26.0, argb(0x88000000))
        .on_press(|_: &mut AppState| {})
        .child(item(
            "px/save-as",
            "ui-save",
            tr("app.saveAs"),
            false,
            s.client.active_preset.is_none(),
            Box::new(|s| open_save_modal(s, true)),
        ))
        .child(item(
            "px/duplicate",
            "ui-copy",
            tr("app.duplicatePreset"),
            false,
            s.client.active_preset_id.is_empty(),
            Box::new(|s| {
                let pid = s.client.active_preset_id.clone();
                let dup_name = tr_args("common.copy", &[("forkedFrom", &s.client.preset_title())]);
                let fld = find_folder_for_preset(&s.client.ext.preset_folders, &pid);
                let fld_opt = if fld.is_empty() { None } else { Some(fld.as_str()) };
                s.proto.duplicate_preset(&pid, Some(&dup_name), fld_opt);
            }),
        ))
        .child(item(
            "px/details",
            "ui-chain",
            tr("app.presetDetails"),
            false,
            s.client.active_preset.is_none(),
            Box::new(|s| {
                let pid = s.client.active_preset_id.clone();
                s.preset_details_scene_idx = 0;
                s.open_preset_details(&pid);
            }),
        ));

    if s.client.ext.feature_enabled("multiRig") {
        card = card.child(item(
            "px/mixer",
            "ui-plus",
            tr("app.addToMultiRigMixer"),
            false,
            s.client.active_preset_id.is_empty(),
            Box::new(|s| {
                let pid = s.client.active_preset_id.clone();
                s.proto.add_active_preset_to_mixer(&pid);
            }),
        ));
    }

    if s.client.ext.feature_enabled("compositeEffects") {
        card = card.child(item(
            "px/composite",
            "ui-effect",
            tr("app.saveAsCompositeEffect"),
            false,
            s.client.active_preset.is_none(),
            Box::new(|s| {
                crate::ui::designers::open_composite_editor_for_active(s, "");
            }),
        ));
    }

    card = card
        .child(el().w_full().h(1.0).my(3.0).fill(theme.modal_border()))
        .child(item(
            "px/export",
            "ui-share",
            tr("app.exportPreset"),
            false,
            s.client.active_preset_id.is_empty(),
            Box::new(|s| {
                let pid = s.client.active_preset_id.clone();
                let title = s.client.preset_title();
                s.proto.export_preset_archive(&[pid], &title);
            }),
        ))
        .child(item(
            "px/import",
            "ui-new",
            tr("app.importPreset"),
            false,
            false,
            Box::new(|s| {
                s.proto.import_preset_archive();
            }),
        ))
        .child(el().w_full().h(1.0).my(3.0).fill(theme.modal_border()))
        .child(item(
            "px/delete",
            "ui-trash",
            tr("common.deletePreset2"),
            true,
            is_factory || s.client.active_preset_id.is_empty(),
            Box::new(|s| {
                let pid = s.client.active_preset_id.clone();
                let pname = s.client.preset_title();
                s.ask_confirm(
                    tr("app.deletePreset2"),
                    tr_args("app.permanentlyDeleteThisCannotBe", &[("pname", &pname)]),
                    tr("common.delete"),
                    crate::app_state::ConfirmAction::DeletePreset(pid),
                );
            }),
        ));

    let x = ((s.viewport[0] - 210.0) * 0.5 + 160.0)
        .min(s.viewport[0] - 224.0)
        .max(16.0);
    let (ax, ay) = anchored_popover_pos(s, "anchor/tb-more", 218.0, 280.0, false, x, 86.0);
    el().key("preset-extra/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(|s: &mut AppState| s.preset_extra_menu_open = false)
        .child(card.absolute(ax, ay))
}

fn flatten_folders(folders: &[crate::model_ext::PresetFolder], depth: usize, out: &mut Vec<(String, String, usize)>) {
    let mut sorted: Vec<&crate::model_ext::PresetFolder> = folders.iter().collect();
    sorted.sort_by(|a, b| compare_names(&a.name, &b.name));

    for f in sorted {
        out.push((f.id.clone(), f.name.clone(), depth));
        flatten_folders(&f.children, depth + 1, out);
    }
}

fn commit_save_preset_modal(s: &mut AppState) {
    let name = s.save_preset_name.text.trim().to_string();

    if name.is_empty() {
        return;
    }

    let cat = s.save_preset_category.text.trim().to_string();
    let desc = s.save_preset_desc.text.trim().to_string();
    let mut tag_set = s.save_preset_selected_tags.clone();

    for extra in s.save_preset_tags.text.split(',') {
        let t = extra.trim().to_lowercase();

        if !t.is_empty() {
            tag_set.insert(t);
        }
    }

    let mut tags: Vec<String> = tag_set.into_iter().collect();
    tags.sort();
    let mode = if s.save_preset_as_mode {
        "save-as"
    } else if s.client.active_preset_created {
        "save-new"
    } else {
        "overwrite"
    };
    let pid = s.client.active_preset_id.clone();
    let fid = s.save_preset_folder_id.clone();
    let peak = s.save_preset_designed_peak;
    let cleaned = s.client.ext.preset_cleanup_cleaned.take();
    s.proto
        .save_preset_detailed(&pid, &name, &cat, &desc, &tags, &fid, mode, peak, cleaned.as_ref());
    s.client.active_preset_dirty = false;
    s.save_preset_modal_open = false;
    s.save_preset_folder_open = false;
    // Wait for engine `presetSaved` confirmation (handled in AppState::poll_engine) before
    // executing `after_save_action` so navigation never races ahead of saving.
}

/// Save / Edit Preset Details modal (`save-preset-modal.html`):
/// Details / Advanced tabs, Folder selector, Preset Name/Category/Description,
/// selectable Tag Chips (`STANDARD_TAGS` + custom tags), and Input Peak Level.
pub fn build_save_preset_modal_overlay(s: &AppState, theme: &Theme) -> El {
    let heading = if s.save_preset_as_mode {
        tr("presets.savePresetAs")
    } else if s.client.active_preset_created {
        tr("common.savePreset")
    } else {
        tr("common.overwritePreset")
    };
    let confirm_lbl = if s.save_preset_as_mode {
        tr("presets.saveNewPreset")
    } else if s.client.active_preset_created {
        tr("common.savePreset")
    } else {
        tr("common.overwritePreset")
    };
    let field = |label: &str, input: El| {
        col()
            .w_full()
            .gap(4.0)
            .child(
                text(label)
                    .font(theme.ui_font(10.0, 700.0).tracking(0.6))
                    .color(theme.modal_text_secondary()),
            )
            .child(
                row()
                    .w_full()
                    .h(32.0)
                    .px(10.0)
                    .center_y()
                    .radius(6.0)
                    .fill(theme.input())
                    .border(1.0, theme.modal_border())
                    .child(input),
            )
    };

    let mut flat_folders: Vec<(String, String, usize)> = Vec::new();
    flatten_folders(&s.client.ext.preset_folders, 0, &mut flat_folders);
    let current_folder_label = if s.save_preset_folder_id.is_empty() {
        tr("app.allPresetsRoot").to_string()
    } else {
        flat_folders
            .iter()
            .find(|(id, _, _)| id == &s.save_preset_folder_id)
            .map(|(_, name, _)| name.clone())
            .unwrap_or_else(|| tr("app.allPresetsRoot").to_string())
    };

    let mut folder_section = col()
        .w_full()
        .gap(4.0)
        .child(
            text(tr_upper("common.saveFolder"))
                .font(theme.ui_font(10.0, 700.0).tracking(0.6))
                .color(theme.modal_text_secondary()),
        )
        .child(
            row()
                .key("sp/folder-trigger")
                .role("combobox")
                .focusable(true)
                .w_full()
                .h(32.0)
                .px(10.0)
                .gap(8.0)
                .center_y()
                .radius(6.0)
                .fill(theme.input())
                .border(
                    1.0,
                    if s.save_preset_folder_open {
                        theme.accent()
                    } else {
                        theme.modal_border()
                    },
                )
                .hover_border(theme.accent())
                .cursor(Cursor::Pointer)
                .on_press(|s: &mut AppState| s.save_preset_folder_open = !s.save_preset_folder_open)
                .child(icon_el(&s.assets, "ui-folder", 13.0, theme.accent()))
                .child(
                    text(current_folder_label)
                        .font(theme.ui_font(12.0, 500.0))
                        .color(theme.modal_text())
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                )
                .child(icon_el(&s.assets, "ui-chevron-down", 10.0, theme.modal_text_muted())),
        );

    if s.save_preset_folder_open {
        let mut flist = col().w_full().gap(2.0);
        let root_active = s.save_preset_folder_id.is_empty();
        flist = flist.child(
            row()
                .key("sp/fld/root")
                .role("option")
                .focusable(true)
                .w_full()
                .h(26.0)
                .px(8.0)
                .center_y()
                .radius(4.0)
                .fill(if root_active {
                    theme.accent_tint()
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(set_alpha(theme.modal_text(), 0.08))
                .cursor(Cursor::Pointer)
                .on_press(|s: &mut AppState| {
                    s.save_preset_folder_id.clear();
                    s.save_preset_folder_open = false;
                })
                .child(
                    text(tr("app.allPresetsRoot"))
                        .font(theme.ui_font(11.5, if root_active { 600.0 } else { 400.0 }))
                        .color(if root_active {
                            theme.accent()
                        } else {
                            theme.modal_text()
                        }),
                ),
        );

        for (fid, fname, depth) in &flat_folders {
            let active = s.save_preset_folder_id == *fid;
            let fid_c = fid.clone();
            let indent = "  ".repeat(*depth + 1);
            flist = flist.child(
                row()
                    .key(format!("sp/fld/{fid}"))
                    .role("option")
                    .focusable(true)
                    .w_full()
                    .h(26.0)
                    .px(8.0)
                    .center_y()
                    .radius(4.0)
                    .fill(if active {
                        theme.accent_tint()
                    } else {
                        Color::TRANSPARENT
                    })
                    .hover_fill(set_alpha(theme.modal_text(), 0.08))
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| {
                        s.save_preset_folder_id = fid_c.clone();
                        s.save_preset_folder_open = false;
                    })
                    .child(
                        text(format!("{indent}{fname}"))
                            .font(theme.ui_font(11.5, if active { 600.0 } else { 400.0 }))
                            .color(if active { theme.accent() } else { theme.modal_text() }),
                    ),
            );
        }

        // Quick create folder inside Save Preset modal
        let new_fld_row = row()
            .w_full()
            .pt(4.0)
            .gap(4.0)
            .center_y()
            .child(
                row()
                    .grow(1.0)
                    .min_w(0.0)
                    .h(24.0)
                    .px(6.0)
                    .center_y()
                    .radius(4.0)
                    .fill(theme.input())
                    .border(1.0, theme.modal_border())
                    .child(
                        text_input(&s.preset_new_folder_name, theme.ui_font(11.0, 400.0))
                            .single_line()
                            .label(tr("common.newFolderName"))
                            .placeholder(tr("app.createNewFolder"), theme.modal_text_muted())
                            .color(theme.modal_text())
                            .grow(1.0)
                            .min_w(0.0)
                            .on_edit(|s: &mut AppState| &mut s.preset_new_folder_name)
                            .on_submit(|s: &mut AppState, _tx| {
                                let nm = s.preset_new_folder_name.text.trim().to_string();

                                if !nm.is_empty() {
                                    s.proto.create_preset_folder(&nm, "");
                                    s.preset_new_folder_name = crate::text_field::TextEdit::new("");
                                }
                            }),
                    ),
            )
            .child(skinned_button(
                "sp/new-fld",
                theme,
                &s.assets,
                ButtonLook::Edged,
                Some("ui-plus"),
                Some(tr("common.add")),
                None,
                24.0,
                10.0,
                s.preset_new_folder_name.text.trim().is_empty(),
                |s| {
                    let nm = s.preset_new_folder_name.text.trim().to_string();

                    if !nm.is_empty() {
                        s.proto.create_preset_folder(&nm, "");
                        s.preset_new_folder_name = crate::text_field::TextEdit::new("");
                    }
                },
            ));

        folder_section = folder_section.child(
            col()
                .w_full()
                .max_h(148.0)
                .padding(6.0)
                .gap(2.0)
                .radius(6.0)
                .fill(theme.modal_bg_raised())
                .border(1.0, theme.modal_border())
                .scroll(ScrollSpec::default())
                .child(flist)
                .child(new_fld_row),
        );
    }

    // Build selectable tag chip rows (explicit 4-per-row chunking to avoid Rune wrap-inside-scroll quirks)
    let std_tags = ui_shared::STANDARD_PRESET_TAGS;
    let mut all_tags: Vec<String> = std_tags.iter().map(|t| t.to_string()).collect();
    let mut custom_tags: Vec<String> = s
        .save_preset_selected_tags
        .iter()
        .filter(|t| !std_tags.iter().any(|st| st == *t))
        .cloned()
        .collect();
    custom_tags.sort();
    all_tags.extend(custom_tags);

    let mut tag_grid = col().w_full().gap(5.0);

    for chunk in all_tags.chunks(4) {
        let mut r = row().w_full().gap(6.0).center_y();

        for tag in chunk {
            let selected = s.save_preset_selected_tags.contains(tag);
            let tag_c = tag.clone();
            r = r.child(
                row()
                    .key(format!("sp/tag/{tag}"))
                    .role("checkbox")
                    .checked(selected)
                    .focusable(true)
                    .px(9.0)
                    .py(4.0)
                    .gap(4.0)
                    .center_y()
                    .radius(12.0)
                    .fill(if selected {
                        theme.accent()
                    } else {
                        theme.modal_bg_raised()
                    })
                    .border(1.0, if selected { theme.accent() } else { theme.modal_border() })
                    .hover_border(theme.accent())
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| {
                        if !s.save_preset_selected_tags.remove(&tag_c) {
                            s.save_preset_selected_tags.insert(tag_c.clone());
                        }
                    })
                    .child(
                        text(tag.as_str())
                            .font(theme.ui_font(10.5, if selected { 700.0 } else { 500.0 }))
                            .color(if selected {
                                theme.on_accent()
                            } else {
                                theme.modal_text_secondary()
                            }),
                    ),
            );
        }

        tag_grid = tag_grid.child(r);
    }

    let custom_tag_row = row()
        .w_full()
        .gap(6.0)
        .center_y()
        .child(
            row()
                .grow(1.0)
                .min_w(0.0)
                .h(26.0)
                .px(8.0)
                .center_y()
                .radius(5.0)
                .fill(theme.input())
                .border(1.0, theme.modal_border())
                .child(
                    text_input(&s.save_preset_tags, theme.ui_font(11.0, 400.0))
                        .single_line()
                        .label(tr("app.addCustomTag"))
                        .placeholder(tr("app.addCustomTagEnter"), theme.modal_text_muted())
                        .color(theme.modal_text())
                        .grow(1.0)
                        .min_w(0.0)
                        .on_edit(|s: &mut AppState| &mut s.save_preset_tags)
                        .on_submit(|s: &mut AppState, _tx| {
                            for part in s.save_preset_tags.text.split(',') {
                                let t = part.trim().to_lowercase();

                                if !t.is_empty() {
                                    s.save_preset_selected_tags.insert(t);
                                }
                            }

                            s.save_preset_tags = crate::text_field::TextEdit::new("");
                        }),
                ),
        )
        .child(skinned_button(
            "sp/add-tag",
            theme,
            &s.assets,
            ButtonLook::Edged,
            Some("ui-plus"),
            Some(tr("app.addTag")),
            None,
            26.0,
            10.0,
            s.save_preset_tags.text.trim().is_empty(),
            |s| {
                for part in s.save_preset_tags.text.split(',') {
                    let t = part.trim().to_lowercase();

                    if !t.is_empty() {
                        s.save_preset_selected_tags.insert(t);
                    }
                }

                s.save_preset_tags = crate::text_field::TextEdit::new("");
            },
        ));

    let tags_section = col()
        .w_full()
        .gap(6.0)
        .child(
            row()
                .w_full()
                .center_y()
                .child(
                    text(tr_upper("common.tags"))
                        .font(theme.ui_font(10.0, 700.0).tracking(0.6))
                        .color(theme.modal_text_secondary()),
                )
                .child(spacer())
                .child(
                    text(tr_args(
                        "library.selected3",
                        &[("selected", &s.save_preset_selected_tags.len())],
                    ))
                    .font(theme.ui_font(9.5, 600.0))
                    .color(theme.modal_text_muted()),
                ),
        )
        .child(tag_grid)
        .child(custom_tag_row);

    let live_peak = s
        .client
        .ext
        .raw_input_peak_hold
        .filter(|(_, t)| t.elapsed().as_secs_f64() < 10.0)
        .map(|(p, _)| p)
        .unwrap_or(s.levels().input.peak_db);
    let peak_row = row()
        .w_full()
        .px(10.0)
        .py(8.0)
        .gap(10.0)
        .center_y()
        .radius(6.0)
        .fill(theme.modal_bg_raised())
        .border(1.0, theme.modal_border())
        .child(
            col()
                .w(0.0)
                .grow(1.0)
                .min_w(0.0)
                .gap(3.0)
                .child(
                    text(tr_upper("presets.inputPeakLevel"))
                        .font(theme.ui_font(9.0, 700.0).tracking(0.6))
                        .color(theme.modal_text_muted()),
                )
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .child(
                            text(tr("presets.rawInputPeak10s"))
                                .font(theme.ui_font(11.0, 500.0))
                                .color(theme.modal_text()),
                        )
                        .child(spacer())
                        .child(
                            text(if live_peak <= -80.0 {
                                "—".to_string()
                            } else {
                                format!("{live_peak:.1} dBFS")
                            })
                            .font(theme.ui_font(11.0, 600.0))
                            .color(theme.modal_text()),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .child(
                            text(tr("presets.designedPeak"))
                                .font(theme.ui_font(10.5, 500.0))
                                .color(theme.modal_text_secondary()),
                        )
                        .child(spacer())
                        .child(
                            text(
                                s.save_preset_designed_peak
                                    .map(|p| format!("{p:.1} dBFS"))
                                    .unwrap_or_else(|| "—".to_string()),
                            )
                            .font(theme.ui_font(10.5, 600.0))
                            .color(theme.modal_text_secondary()),
                        ),
                ),
        )
        .child(skinned_button(
            "sp/apply-peak",
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(tr("common.applyCurrent")),
            None,
            24.0,
            10.0,
            live_peak <= -80.0,
            move |s| {
                s.save_preset_designed_peak = Some(live_peak);
            },
        ));

    let tabs = row()
        .w_full()
        .gap(6.0)
        .child(skinned_button(
            "sp/tab-details",
            theme,
            &s.assets,
            if s.save_preset_tab == crate::app_state::SavePresetTab::Details {
                ButtonLook::Active
            } else {
                ButtonLook::Edged
            },
            None,
            Some(tr("common.details")),
            None,
            24.0,
            10.5,
            false,
            |s| s.save_preset_tab = crate::app_state::SavePresetTab::Details,
        ))
        .child(skinned_button(
            "sp/tab-adv",
            theme,
            &s.assets,
            if s.save_preset_tab == crate::app_state::SavePresetTab::Advanced {
                ButtonLook::Active
            } else {
                ButtonLook::Edged
            },
            None,
            Some(tr("common.advanced")),
            None,
            24.0,
            10.5,
            false,
            |s| {
                s.save_preset_tab = crate::app_state::SavePresetTab::Advanced;
                s.proto.validate_preset(None);
            },
        ));

    let tab_body = if s.save_preset_tab == crate::app_state::SavePresetTab::Details {
        col()
            .w_full()
            .gap(10.0)
            .child(folder_section)
            .child(field(
                tr_upper("common.presetName"),
                text_input(&s.save_preset_name, theme.ui_font(12.0, 500.0))
                    .key("sp/name-input")
                    .single_line()
                    .label(tr("common.presetName"))
                    .placeholder(tr("app.enterPresetName"), theme.modal_text_muted())
                    .color(theme.modal_text())
                    .grow(1.0)
                    .min_w(0.0)
                    .autofocus()
                    .select_all_on_focus(true)
                    .on_layout_tx(|s: &mut AppState, _r, tx: &mut rune::Tx| {
                        if s.pending_focus_key.as_deref() == Some("sp/name-input") {
                            s.pending_focus_key = None;
                            tx.focus("sp/name-input", true);
                        } else {
                            tx.live_only();
                        }
                    })
                    .on_edit(|s: &mut AppState| &mut s.save_preset_name)
                    .on_submit(|s: &mut AppState, _tx| commit_save_preset_modal(s)),
            ))
            .child(field(
                tr_upper("common.category"),
                text_input(&s.save_preset_category, theme.ui_font(12.0, 500.0))
                    .single_line()
                    .label(tr("common.category"))
                    .placeholder(tr("common.category"), theme.modal_text_muted())
                    .color(theme.modal_text())
                    .grow(1.0)
                    .min_w(0.0)
                    .on_edit(|s: &mut AppState| &mut s.save_preset_category)
                    .on_submit(|s: &mut AppState, _tx| commit_save_preset_modal(s)),
            ))
            .child(
                col()
                    .w_full()
                    .gap(4.0)
                    .child(
                        text(tr_upper("common.description"))
                            .font(theme.ui_font(10.0, 700.0).tracking(0.6))
                            .color(theme.modal_text_secondary()),
                    )
                    .child(
                        el().w_full()
                            .h(64.0)
                            .padding(8.0)
                            .radius(6.0)
                            .fill(theme.input())
                            .border(1.0, theme.modal_border())
                            .child(
                                text_input(&s.save_preset_desc, theme.ui_font(11.5, 400.0))
                                    .label(tr("common.description"))
                                    .placeholder(tr("app.optionalToneNotes"), theme.modal_text_muted())
                                    .color(theme.modal_text())
                                    .w_full()
                                    .h_full()
                                    .on_edit(|s: &mut AppState| &mut s.save_preset_desc),
                            ),
                    ),
            )
            .child(tags_section)
            .child(peak_row)
    } else {
        let (val_ok, val_errs, backend_json) = s
            .client
            .ext
            .preset_validation
            .as_ref()
            .map(|(ok, errs, js)| (Some(*ok), errs.clone(), js.clone()))
            .unwrap_or((None, Vec::new(), String::new()));
        let json_preview = if !backend_json.is_empty() {
            backend_json
        } else if let Some(p) = &s.client.active_preset {
            let summary = json!({
                "id": p.id,
                "name": s.save_preset_name.text.trim(),
                "category": s.save_preset_category.text.trim(),
                "folderId": s.save_preset_folder_id,
                "tags": s.save_preset_selected_tags.iter().collect::<Vec<_>>(),
                "scenes": p.scenes.len(),
                "nodes": p.graph.nodes.len(),
            });
            serde_json::to_string_pretty(&summary).unwrap_or_default()
        } else {
            "{}".to_string()
        };
        let mut adv = col().w_full().gap(8.0).child(
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .child(
                    text(tr("app.presetValidationJson"))
                        .font(theme.ui_font(10.0, 700.0).tracking(0.6))
                        .color(theme.modal_text_secondary()),
                )
                .child(spacer())
                .child(skinned_button(
                    "sp/validate",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-check"),
                    Some(tr("common.validate")),
                    None,
                    24.0,
                    10.0,
                    false,
                    |s| {
                        s.proto.validate_preset(None);
                    },
                ))
                .child(skinned_button(
                    "sp/cleanup",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-refresh"),
                    Some(tr("common.cleanUp")),
                    None,
                    24.0,
                    10.0,
                    false,
                    |s| {
                        s.proto.cleanup_preset(None);
                    },
                ))
                .child(skinned_button(
                    "sp/measure-lvl",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-gauge"),
                    Some(if s.client.ext.preset_level.loading {
                        tr("app.measuring")
                    } else {
                        tr("app.measureLevel")
                    }),
                    None,
                    24.0,
                    10.0,
                    s.client.ext.preset_level.loading || s.client.active_preset_id.is_empty(),
                    |s| {
                        let pid = s.client.active_preset_id.clone();
                        let sid = s.client.active_scene_id.clone();
                        s.proto.measure_preset_level(&mut s.client, &pid, &sid);
                    },
                )),
        );
        let pl = &s.client.ext.preset_level;

        if !pl.error.is_empty() {
            adv = adv.child(
                el().w_full()
                    .px(8.0)
                    .py(5.0)
                    .radius(6.0)
                    .fill(set_alpha(theme.warning(), 0.14))
                    .border(1.0, set_alpha(theme.warning(), 0.45))
                    .child(
                        text(tr_args("app.levelMeasurement", &[("error", &pl.error)]))
                            .font(theme.ui_font(10.0, 600.0))
                            .color(theme.warning())
                            .wrap(),
                    ),
            );
        } else if pl.integrated_lufs.is_some() || pl.peak_dbfs.is_some() {
            let lufs = pl
                .integrated_lufs
                .map(|v| tr_args("common.lufs", &[("value", &format!("{:.1}", v))]))
                .unwrap_or_else(|| "—".into());
            let pk = pl
                .peak_dbfs
                .map(|v| format!("{v:.1} dBFS"))
                .unwrap_or_else(|| "—".into());
            let rms = pl
                .rms_dbfs
                .map(|v| format!("{v:.1} dBFS"))
                .unwrap_or_else(|| "—".into());
            adv = adv.child(
                row()
                    .w_full()
                    .px(8.0)
                    .py(5.0)
                    .gap(10.0)
                    .center_y()
                    .radius(6.0)
                    .fill(theme.modal_bg_raised())
                    .border(1.0, theme.modal_border())
                    .child(
                        text(tr("app.measuredLevel"))
                            .font(theme.ui_font(8.5, 700.0).tracking(0.6))
                            .color(theme.modal_text_muted()),
                    )
                    .child(
                        text(tr_args(
                            "app.integratedPeakRms",
                            &[("lufs", &lufs), ("value", &pk), ("rms", &rms)],
                        ))
                        .font(theme.ui_font(10.5, 600.0))
                        .color(theme.accent()),
                    ),
            );
        }

        if let Some(ok) = val_ok {
            if ok {
                adv = adv.child(
                    row()
                        .w_full()
                        .px(8.0)
                        .py(5.0)
                        .gap(6.0)
                        .center_y()
                        .radius(6.0)
                        .fill(set_alpha(theme.success(), 0.14))
                        .border(1.0, set_alpha(theme.success(), 0.45))
                        .child(icon_el(&s.assets, "ui-check", 11.0, theme.success()))
                        .child(
                            text(tr("app.presetJsonIsValid"))
                                .font(theme.ui_font(10.5, 600.0))
                                .color(theme.success()),
                        ),
                );
            } else {
                let mut err_col = col()
                    .w_full()
                    .padding(8.0)
                    .gap(3.0)
                    .radius(6.0)
                    .fill(set_alpha(theme.error(), 0.14))
                    .border(1.0, set_alpha(theme.error(), 0.5));

                for e in &val_errs {
                    err_col = err_col.child(
                        text(format!("• {e}"))
                            .font(theme.ui_font(10.5, 500.0))
                            .color(theme.error())
                            .wrap(),
                    );
                }

                adv = adv.child(err_col);
            }
        }

        if !s.client.ext.preset_cleanup_report.is_empty() {
            adv = adv.child(
                el().w_full()
                    .px(8.0)
                    .py(5.0)
                    .radius(6.0)
                    .fill(theme.modal_bg_raised())
                    .border(1.0, theme.modal_border())
                    .child(
                        text(s.client.ext.preset_cleanup_report.join(" · "))
                            .font(theme.ui_font(10.0, 500.0))
                            .color(theme.modal_text_secondary())
                            .wrap(),
                    ),
            );
        }

        adv.child(
            col()
                .w_full()
                .h(220.0)
                .padding(10.0)
                .radius(6.0)
                .fill(theme.input())
                .border(1.0, theme.modal_border())
                .scroll(ScrollSpec::default())
                .child(
                    text(json_preview)
                        .font(theme.ui_font(10.5, 400.0))
                        .color(theme.modal_text_secondary()),
                ),
        )
    };

    let card = col()
        .key("save-preset/card")
        .w(s.fit_w(540.0))
        // A fixed height: its scroll body grows into it (with only max_h it collapses to 0).
        .h(s.fit_h((s.viewport[1] - 48.0).clamp(360.0, 720.0)))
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
                .child(text(heading).font(theme.title_font(14.5)).color(theme.modal_text()))
                .child(spacer())
                .child(skinned_button(
                    "sp/close",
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
                        s.save_preset_modal_open = false;
                        s.after_save_action = None;
                    },
                )),
        )
        .child(tabs)
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(tab_body),
        )
        .child(
            row()
                .w_full()
                .justify_end()
                .gap(8.0)
                .child(skinned_button(
                    "sp/cancel",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("common.cancel")),
                    None,
                    28.0,
                    11.5,
                    false,
                    |s| {
                        s.save_preset_modal_open = false;
                        s.after_save_action = None;
                    },
                ))
                .child(skinned_button(
                    "sp/confirm",
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    Some("ui-save"),
                    Some(confirm_lbl),
                    None,
                    28.0,
                    11.5,
                    s.save_preset_name.text.trim().is_empty(),
                    |s| {
                        commit_save_preset_modal(s);
                    },
                )),
        );

    el().key("save-preset/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0xB3000000))
        .on_press(|s: &mut AppState| {
            s.save_preset_modal_open = false;
            s.after_save_action = None;
        })
        .child(card)
}

/// Unsaved Changes prompt shown when switching away from an edited preset (Save / Discard / Cancel).
pub fn build_unsaved_changes_modal_overlay(s: &AppState, theme: &Theme) -> El {
    let Some(pending) = s.pending_preset_action.clone() else {
        return el();
    };
    let is_factory = s
        .client
        .find_preset_summary(&s.client.active_preset_id)
        .is_some_and(|p| p.source == "factory");
    let preset_name = s.client.preset_title();

    let p_discard = pending.clone();
    let p_save = pending;

    let card = col()
        .key("unsaved-modal/card")
        .w(s.fit_w(420.0))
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
                .gap(8.0)
                .child(
                    text(tr("common.unsavedChanges"))
                        .font(theme.title_font(14.5))
                        .color(theme.modal_text()),
                )
                .child(spacer())
                .child(skinned_button(
                    "unsaved/close",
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
                        s.pending_preset_action = None;
                    },
                )),
        )
        .child(
            text(tr_args("app.hasUnsavedChangesDoYou", &[("presetName", &preset_name)]))
                .font(theme.ui_font(12.0, 400.0))
                .color(theme.modal_text_secondary())
                .w_full()
                .wrap(),
        )
        .child(
            row()
                .w_full()
                .justify_end()
                .gap(8.0)
                .pt(4.0)
                .child(skinned_button(
                    "unsaved/cancel",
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
                        s.pending_preset_action = None;
                    },
                ))
                .child(skinned_button(
                    "unsaved/discard",
                    theme,
                    &s.assets,
                    ButtonLook::Unsaved,
                    None,
                    Some(tr("common.discard")),
                    None,
                    28.0,
                    11.0,
                    false,
                    move |s| {
                        s.execute_preset_action(p_discard.clone());
                    },
                ))
                .child(skinned_button(
                    "unsaved/save",
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    Some("ui-save"),
                    Some(if is_factory {
                        tr("app.saveAs")
                    } else {
                        tr("common.save")
                    }),
                    None,
                    28.0,
                    11.0,
                    false,
                    move |s| {
                        s.pending_preset_action = None;
                        s.after_save_action = Some(p_save.clone());

                        if is_factory || s.client.active_preset_created {
                            open_save_modal(s, is_factory);
                        } else {
                            s.proto.save_preset(&s.client);
                        }
                    },
                )),
        );

    el().key("unsaved-modal/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0xB3000000))
        .on_press(|s: &mut AppState| s.pending_preset_action = None)
        .child(card)
}

fn is_safe_http_url(url: &str) -> bool {
    let u = url.trim().to_ascii_lowercase();
    u.starts_with("https://") || u.starts_with("http://")
}

fn parse_semver_tuple(v: &str) -> Option<(u64, u64, u64)> {
    let clean = v.trim().trim_start_matches('v').trim_start_matches('V');
    let core = clean.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let maj = parts.next()?.parse::<u64>().ok()?;
    let min = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let pat = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((maj, min, pat))
}

fn is_newer_semver(current: &str, candidate: &str) -> bool {
    match (parse_semver_tuple(current), parse_semver_tuple(candidate)) {
        (Some(c), Some(n)) => n > c,
        _ => !candidate.trim().is_empty() && candidate.trim() != current.trim(),
    }
}

/// A line of markdown as one wrapping text: `**bold**`, `*italic*` and `[label](url)`.
fn render_markdown_inline_row(line: &str, theme: &Theme, base_col: Color) -> El {
    let mut shown = String::new();
    let mut spans = Vec::new();
    let mut links = Vec::new();
    let mut rest = line;

    while let Some(ch) = rest.chars().next() {
        let from = shown.len();

        if let Some((bold, after)) = rest.strip_prefix("**").and_then(|r| r.split_once("**")) {
            shown.push_str(bold);
            spans.push(Span::new(from, shown.len()).weight(700.0).color(theme.modal_text()));
            rest = after;
        } else if let Some((italic, after)) = rest
            .strip_prefix('*')
            .and_then(|r| r.split_once('*'))
            .filter(|(t, _)| !t.is_empty())
        {
            shown.push_str(italic);
            spans.push(
                Span::new(from, shown.len())
                    .italic()
                    .color(theme.modal_text_secondary()),
            );
            rest = after;
        } else if let Some((label, (href, after))) = rest
            .strip_prefix('[')
            .and_then(|r| r.split_once("]("))
            .and_then(|(label, r)| Some((label, r.split_once(')')?)))
        {
            shown.push_str(label);
            let safe = is_safe_http_url(href);
            spans.push(
                Span::new(from, shown.len())
                    .weight(600.0)
                    .color(if safe { theme.accent() } else { base_col }),
            );

            if safe {
                links.push(Link::new(from..shown.len(), href.trim()).help(href.trim()));
            }

            rest = after;
        } else {
            shown.push(ch);
            rest = &rest[ch.len_utf8()..];
        }
    }

    let line = rich(shown, spans)
        .font(theme.ui_font(11.0, 400.0))
        .color(base_col)
        .w_full()
        .on_link(|s: &mut AppState, href, _tx| s.proto.open_url(href));
    links.into_iter().fold(line, El::link)
}

/// Update Available Modal (`update-modal.html`).
pub fn build_update_modal_overlay(s: &AppState, theme: &Theme) -> El {
    if !s.update_modal_open {
        return el();
    }

    let ai = &s.client.ext.app_info;
    let url = ai.update_url.clone();
    let url_safe = is_safe_http_url(&url);
    let is_newer = is_newer_semver(&ai.version, &ai.update_available_version);
    let card = col()
        .key("upd-modal/card")
        .w(s.fit_w(480.0))
        .max_h(s.fit_h((s.viewport[1] - 64.0).max(300.0)))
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
                .gap(8.0)
                .child(
                    text(if is_newer {
                        tr_args(
                            "app.soundshedGuitarVAvailable",
                            &[("version", &ai.update_available_version)],
                        )
                    } else {
                        tr_args("app.soundshedGuitarVUpTo", &[("version", &ai.version)])
                    })
                    .font(theme.title_font(15.0))
                    .color(theme.modal_text())
                    .w(0.0)
                    .grow(1.0)
                    .min_w(0.0)
                    .wrap(),
                )
                .child(skinned_button(
                    "upd/x",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-close"),
                    None,
                    Some(24.0),
                    24.0,
                    12.0,
                    false,
                    |s| {
                        s.update_modal_open = false;
                    },
                )),
        )
        .child(
            text(tr_args(
                "app.installedVersionV",
                &[("version", &ai.version), ("value", &ai.os), ("cpu", &ai.cpu)],
            ))
            .font(theme.ui_font(11.0, 500.0))
            .color(theme.modal_text_muted()),
        )
        .child({
            let raw_notes = if ai.update_notes.is_empty() {
                tr("app.aNewerVersionOfSoundshed")
            } else {
                ai.update_notes.as_str()
            };
            let mut notes_col = col().w_full().gap(4.0);

            for line in raw_notes.lines() {
                let trimmed = line.trim();

                if trimmed.is_empty() {
                    notes_col = notes_col.child(el().h(4.0));
                } else if let Some(h) = trimmed
                    .strip_prefix("### ")
                    .or_else(|| trimmed.strip_prefix("## "))
                    .or_else(|| trimmed.strip_prefix("# "))
                {
                    notes_col = notes_col.child(
                        text(h.trim())
                            .font(theme.ui_font(12.0, 700.0))
                            .color(theme.modal_text()),
                    );
                } else if let Some(q) = trimmed.strip_prefix("> ") {
                    notes_col = notes_col.child(
                        row()
                            .w_full()
                            .pl(8.0)
                            .py(3.0)
                            .gap(8.0)
                            .child(el().w(2.5).h(16.0).radius(1.0).fill(theme.accent()))
                            .child(
                                render_markdown_inline_row(q.trim(), theme, theme.modal_text_muted())
                                    .grow(1.0)
                                    .min_w(0.0),
                            ),
                    );
                } else if let Some(b) = trimmed.strip_prefix("- ").or_else(|| trimmed.strip_prefix("* ")) {
                    notes_col = notes_col.child(
                        row()
                            .w_full()
                            .gap(6.0)
                            .child(text("•").font(theme.ui_font(11.0, 700.0)).color(theme.accent()))
                            .child(
                                render_markdown_inline_row(b.trim(), theme, theme.modal_text_secondary())
                                    .grow(1.0)
                                    .min_w(0.0),
                            ),
                    );
                } else {
                    notes_col =
                        notes_col.child(render_markdown_inline_row(trimmed, theme, theme.modal_text_secondary()));
                }
            }

            col()
                .w_full()
                .grow(1.0)
                .min_h(80.0)
                .max_h(240.0)
                .padding(10.0)
                .radius(8.0)
                .fill(theme.input())
                .border(1.0, theme.modal_border())
                .scroll(ScrollSpec::default())
                .child(notes_col)
        })
        .child(
            row()
                .w_full()
                .justify_end()
                .gap(8.0)
                .child(skinned_button(
                    "upd/later",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("app.later")),
                    None,
                    28.0,
                    11.0,
                    false,
                    |s| {
                        s.update_modal_open = false;
                    },
                ))
                .child(if url_safe && is_newer {
                    skinned_button(
                        "upd/dl",
                        theme,
                        &s.assets,
                        ButtonLook::Primary,
                        Some("ui-share"),
                        Some(tr("app.downloadUpdate")),
                        None,
                        28.0,
                        11.0,
                        false,
                        move |s| {
                            s.proto.open_url(&url);
                            s.update_modal_open = false;
                        },
                    )
                } else {
                    el()
                }),
        );

    el().key("upd-modal/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0xB3000000))
        .on_press(|s: &mut AppState| s.update_modal_open = false)
        .child(card)
}

/// Input Mode dropdown flyout: the modes with their routing icons, what stands in the way of each,
/// the fallback badge and the note, all as the engine words them.
pub fn build_input_mode_flyout_overlay(s: &AppState, theme: &Theme) -> El {
    let im = &s.client.ext.input_mode;
    let mut list = col().w_full().gap(4.0);

    for option in &im.options {
        let active = im.shown_mode == option.mode;
        let disabled = !option.unavailable.is_empty();
        let desc = if disabled {
            &option.unavailable
        } else {
            &option.description
        };

        let icon_badge = el()
            .size(46.0, 34.0)
            .center()
            .radius(6.0)
            .fill(if active { theme.accent_tint() } else { theme.input() })
            .border(
                1.0,
                if active {
                    set_alpha(theme.accent(), 0.55)
                } else {
                    theme.modal_border()
                },
            )
            .child(icon_rect_el(
                &s.assets,
                &option.icon,
                30.0,
                20.0,
                if active {
                    theme.accent()
                } else {
                    theme.modal_text_secondary()
                },
            ));

        let mut row_el = row()
            .key(format!("imode/{}", option.mode))
            .role("option")
            .w_full()
            .px(8.0)
            .py(6.0)
            .gap(10.0)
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
                    set_alpha(theme.accent(), 0.5)
                } else {
                    Color::TRANSPARENT
                },
            )
            .child(icon_badge)
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(1.0)
                    .child(
                        text(option.name.as_str())
                            .font(theme.ui_font(12.0, 600.0))
                            .color(if active { theme.accent() } else { theme.modal_text() }),
                    )
                    .child(
                        text(desc.as_str())
                            .font(theme.ui_font(10.0, 400.0))
                            .color(theme.modal_text_muted()),
                    ),
            )
            .child(if active {
                icon_el(&s.assets, "ui-check", 13.0, theme.accent())
            } else {
                el().size(13.0, 13.0)
            });

        if disabled {
            row_el = row_el.opacity(0.45).disabled(true).focusable(false);
        } else {
            let id = option.mode.clone();
            row_el = row_el
                .focusable(true)
                .hover_fill(set_alpha(theme.modal_text(), 0.06))
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    s.client.ext.input_mode.choose(&id);
                    s.hide_other_input_hint();
                    s.proto.set_input_mode(&id);
                    s.input_mode_flyout_open = false;
                });
        }

        list = list.child(row_el);
    }

    let mut card = col()
        .key("imode/card")
        .w(s.fit_w(316.0))
        .max_h(s.dialog_room())
        .scroll(ScrollSpec::default())
        .padding(10.0)
        .gap(6.0)
        .radius(10.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(10.0, 28.0, argb(0x88000000))
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .px(4.0)
                .center_y()
                .child(
                    text(tr("app.inputRouting"))
                        .font(theme.ui_font(9.5, 700.0).tracking(0.8))
                        .color(theme.modal_text_muted()),
                )
                .child(spacer())
                .child(if !im.fallback.is_empty() {
                    el().px(6.0)
                        .py(2.0)
                        .radius(4.0)
                        .fill(set_alpha(theme.warning(), 0.16))
                        .child(
                            text(tr_args("common.running", &[("effectiveMode", &im.fallback)]))
                                .font(theme.ui_font(9.0, 700.0))
                                .color(theme.warning()),
                        )
                } else {
                    el()
                }),
        )
        .child(list);

    if !im.note.is_empty() {
        card = card.child(
            el().w_full().px(6.0).pt(4.0).child(
                text(im.note.as_str())
                    .font(theme.ui_font(10.0, 400.0))
                    .color(theme.modal_text_muted())
                    .wrap(),
            ),
        );
    }

    let (ax, ay) = if let Some(r) = s.anchor_rects.get("anchor/input-mode").copied() {
        // record_anchor reports [x, y, width, height]: open under the trigger's bottom edge.
        (
            r[0].clamp(8.0, (s.viewport[0] - s.fit_w(316.0) - 8.0).max(8.0)),
            (r[1] + r[3] + 6.0).clamp(8.0, (s.viewport[1] - 260.0).max(8.0)),
        )
    } else {
        (
            56.0_f32.min((s.viewport[0] - 8.0).max(8.0)),
            152.0_f32.min((s.viewport[1] - 8.0).max(8.0)),
        )
    };

    el().key("imode/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(|s: &mut AppState| s.input_mode_flyout_open = false)
        .child(card.absolute(ax, ay))
}

/// Non-modal popover anchored under the input mode trigger when sustained audio is detected
/// on the unselected mono input channel (matching `core/ui/ts/inputModeHint.ts`).
pub fn build_other_input_hint_overlay(s: &AppState, theme: &Theme) -> El {
    let h = &s.client.ext.other_input_hint;
    let Some(sugg) = h.suggested_mode.clone() else {
        return el();
    };
    let active_num = if sugg == "mono2" { 2 } else { 1 };
    let current_num = if h.source_mode == "mono2" { 2 } else { 1 };
    let icon_name = if sugg == "mono2" { "ui-im-mono2" } else { "ui-im-mono1" };
    let sugg_click = sugg.clone();

    let card = col()
        .key("imode-hint/card")
        .w(s.fit_w(258.0))
        .max_h(s.dialog_room())
        .scroll(ScrollSpec::default())
        .padding(10.0)
        .gap(8.0)
        .radius(10.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.accent())
        .shadow(8.0, 24.0, argb(0x77000000))
        .on_hover_change(|s: &mut AppState, hovered, _tx| {
            s.client.ext.other_input_hint.hovered = hovered;

            if !hovered {
                s.client.ext.other_input_hint.shown_at = Some(std::time::Instant::now());
            }
        })
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_start()
                .child(
                    el().size(38.0, 28.0)
                        .center()
                        .radius(6.0)
                        .fill(theme.accent_tint())
                        .border(1.0, set_alpha(theme.accent(), 0.5))
                        .child(icon_rect_el(&s.assets, icon_name, 26.0, 17.0, theme.accent())),
                )
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(2.0)
                        .child(
                            text(tr_args("common.signalOnInput", &[("activeInputNum", &active_num)]))
                                .font(theme.ui_font(11.5, 700.0))
                                .color(theme.modal_text()),
                        )
                        .child(
                            text(tr_args(
                                "common.inputIsCurrentlySelected",
                                &[("inputNum", &current_num)],
                            ))
                            .font(theme.ui_font(10.0, 400.0))
                            .color(theme.modal_text_muted()),
                        ),
                )
                .child(
                    el().key("imode-hint/close")
                        .role("button")
                        .focusable(true)
                        .size(20.0, 20.0)
                        .center()
                        .radius(4.0)
                        .hover_fill(set_alpha(theme.modal_text(), 0.1))
                        .cursor(Cursor::Pointer)
                        .on_press(|s: &mut AppState| s.dismiss_other_input_hint())
                        .child(icon_el(&s.assets, "ui-close", 11.0, theme.modal_text_muted())),
                ),
        )
        .child(skinned_button(
            "imode-hint/switch",
            theme,
            &s.assets,
            ButtonLook::Primary,
            None,
            Some(&tr_args("common.switchToInput", &[("activeInputNum", &active_num)])),
            None,
            26.0,
            11.0,
            false,
            move |s| {
                s.client.ext.input_mode.choose(&sugg_click);
                s.hide_other_input_hint();
                s.proto.set_input_mode(&sugg_click);
            },
        ));

    let (ax, ay) = if let Some(r) = s.anchor_rects.get("anchor/input-mode").copied() {
        let cx = r[0] + r[2] * 0.5 - 129.0;
        (
            cx.clamp(8.0, (s.viewport[0] - s.fit_w(258.0) - 8.0).max(8.0)),
            (r[1] + r[3] + 6.0).clamp(8.0, (s.viewport[1] - 110.0).max(8.0)),
        )
    } else {
        (
            50.0_f32.min((s.viewport[0] - 8.0).max(8.0)),
            152.0_f32.min((s.viewport[1] - 8.0).max(8.0)),
        )
    };

    card.absolute(ax, ay)
}

/// Input Levelling & Global Pickup Match flyout (`inputCalibration.ts`).
pub fn build_input_levelling_flyout_overlay(s: &AppState, theme: &Theme) -> El {
    let il = &s.client.ext.input_levelling;
    let mut rows = col().w_full().gap(4.0);
    let none_active = il.active_id.is_empty();
    rows = rows.child(
        row()
            .key("il/none")
            .w_full()
            .px(10.0)
            .py(7.0)
            .center_y()
            .radius(6.0)
            .fill(if none_active {
                theme.accent_tint()
            } else {
                Color::TRANSPARENT
            })
            .border(
                1.0,
                if none_active {
                    set_alpha(theme.accent(), 0.5)
                } else {
                    Color::TRANSPARENT
                },
            )
            .hover_fill(set_alpha(theme.modal_text(), 0.06))
            .cursor(Cursor::Pointer)
            .on_press(|s: &mut AppState| {
                s.client.ext.input_levelling.active_id.clear();
                s.proto.select_input_levelling_profile("");
                s.input_levelling_flyout_open = false;
            })
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(1.0)
                    .child(
                        text(tr("app.noLevelling00Db"))
                            .font(theme.ui_font(12.0, 600.0))
                            .color(if none_active {
                                theme.accent()
                            } else {
                                theme.modal_text()
                            }),
                    )
                    .child(
                        text(tr("settings.useRawInputWithoutA"))
                            .font(theme.ui_font(9.5, 400.0))
                            .color(theme.modal_text_muted())
                            .wrap(),
                    ),
            ),
    );

    for prof in &il.profiles {
        let active = il.active_id == prof.id;
        let pid1 = prof.id.clone();
        let pid2 = prof.id.clone();
        let pname = prof.name.clone();
        let sub_parts: Vec<String> = [
            if !prof.description.is_empty() {
                Some(prof.description.clone())
            } else {
                None
            },
            prof.peak_dbfs
                .map(|pk| tr_args("app.peakDbfs", &[("value", &format!("{:.1}", pk))])),
        ]
        .into_iter()
        .flatten()
        .collect();
        let subtitle = sub_parts.join(" · ");
        rows = rows.child(
            row()
                .key(format!("il/p/{}", prof.id))
                .w_full()
                .px(10.0)
                .py(7.0)
                .gap(8.0)
                .center_y()
                .radius(6.0)
                .fill(if active {
                    theme.accent_tint()
                } else {
                    Color::TRANSPARENT
                })
                .border(
                    1.0,
                    if active {
                        set_alpha(theme.accent(), 0.5)
                    } else {
                        Color::TRANSPARENT
                    },
                )
                .hover_fill(set_alpha(theme.modal_text(), 0.06))
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    s.client.ext.input_levelling.active_id = pid1.clone();
                    s.proto.select_input_levelling_profile(&pid1);
                    s.input_levelling_flyout_open = false;
                })
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(
                            text(prof.name.as_str())
                                .font(theme.ui_font(12.0, 600.0))
                                .color(theme.modal_text())
                                .truncate(),
                        )
                        .child(if !subtitle.is_empty() {
                            text(subtitle)
                                .font(theme.ui_font(9.5, 400.0))
                                .color(theme.modal_text_muted())
                                .truncate()
                        } else {
                            el()
                        }),
                )
                .child(
                    text(format!("{:+.1} dB", prof.trim_db))
                        .font(theme.ui_font(11.0, 700.0))
                        .color(theme.accent()),
                )
                .child(skinned_button(
                    &format!("il/del/{}", prof.id),
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-trash"),
                    None,
                    Some(22.0),
                    22.0,
                    11.0,
                    false,
                    move |s| {
                        s.ask_confirm(
                            tr("settings.deleteInputLevellingProfile2"),
                            tr_args("settings.deleteInputLevellingProfile", &[("name", &pname)]),
                            tr("common.delete"),
                            crate::app_state::ConfirmAction::DeleteInputLevellingProfile(pid2.clone()),
                        );
                    },
                )),
        );
    }

    let pickup_enabled = s.client.ext.feature_enabled("pickupMatch");
    let show_pickup_tab = s.input_levelling_tab == crate::app_state::InputLevellingTab::PickupMatch;
    let gc = &s.client.global_chain;

    let mut card = col()
        .key("il/card")
        .w(s.fit_w(340.0))
        .max_h(s.dialog_room())
        .scroll(ScrollSpec::default())
        .padding(12.0)
        .gap(10.0)
        .radius(10.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(10.0, 28.0, argb(0x88000000))
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .gap(6.0)
                .child(
                    text(tr("common.levelling"))
                        .font(theme.title_font(13.0))
                        .color(theme.modal_text()),
                )
                .child(spacer())
                .child(
                    text(tr_args(
                        "app.peakDbfs",
                        &[("value", &format!("{:.1}", s.levels().input.peak_db))],
                    ))
                    .font(theme.ui_font(10.5, 600.0))
                    .color(theme.modal_text_secondary()),
                ),
        );

    if pickup_enabled {
        card = card.child(
            row()
                .w_full()
                .gap(6.0)
                .child(skinned_button(
                    "il/tab/lvl",
                    theme,
                    &s.assets,
                    if !show_pickup_tab {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    None,
                    Some(tr("common.levelling")),
                    None,
                    24.0,
                    10.5,
                    false,
                    |s| {
                        s.input_levelling_tab = crate::app_state::InputLevellingTab::Levelling;
                    },
                ))
                .child(skinned_button(
                    "il/tab/pm",
                    theme,
                    &s.assets,
                    if show_pickup_tab {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    None,
                    Some(tr("common.pickupMatch")),
                    None,
                    24.0,
                    10.5,
                    false,
                    |s| {
                        s.input_levelling_tab = crate::app_state::InputLevellingTab::PickupMatch;
                    },
                )),
        );
    }

    if show_pickup_tab && !pickup_enabled {
        card = card.child(
            col()
                .w_full()
                .padding(10.0)
                .gap(8.0)
                .radius(6.0)
                .fill(theme.modal_bg_raised())
                .border(1.0, theme.modal_border())
                .child(
                    text(tr("pickup.pickupMatchIsNotAvailable"))
                        .font(theme.ui_font(11.0, 500.0))
                        .color(theme.modal_text_secondary())
                        .wrap(),
                )
                .child(skinned_button(
                    "il/pm/open-features",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("settings.features")),
                    None,
                    24.0,
                    10.5,
                    false,
                    |s| {
                        s.input_levelling_flyout_open = false;
                        s.page = crate::model::Page::Settings;
                        s.settings_tab = crate::app_state::SettingsTab::Ui;
                        s.settings_ui_subtab = crate::app_state::UiSubTab::Features;
                    },
                )),
        );
    } else if show_pickup_tab {
        let pm_info = s.client.find_effect_type(crate::model_ext::GUID_PICKUP_MATCH);
        let src_labels: Vec<String> = pm_info
            .and_then(|e| e.find_param("source"))
            .map(|p| p.labels.clone())
            .unwrap_or_default();
        let tgt_labels: Vec<String> = pm_info
            .and_then(|e| e.find_param("target"))
            .map(|p| p.labels.clone())
            .unwrap_or_default();
        let src_cur = gc.pickup_params.get("source").copied().unwrap_or(0.0).round() as i32;
        let tgt_cur = gc.pickup_params.get("target").copied().unwrap_or(0.0).round() as i32;
        let pm_mix = gc.pickup_params.get("mix").copied().unwrap_or(1.0);
        let pm_out = gc.pickup_params.get("outputGain").copied().unwrap_or(0.0);
        let src_name = src_labels
            .get(src_cur.max(0) as usize)
            .cloned()
            .unwrap_or_else(|| tr_args("app.pickup", &[("srcCur", &src_cur)]));
        let tgt_name = tgt_labels
            .get(tgt_cur.max(0) as usize)
            .cloned()
            .unwrap_or_else(|| tr_args("app.pickup", &[("srcCur", &tgt_cur)]));
        let src_len = src_labels.len().max(1);
        let tgt_len = tgt_labels.len().max(1);
        card = card
            .child(
                row()
                    .w_full()
                    .center_y()
                    .child(
                        text(tr("app.globalPickupMatch"))
                            .font(theme.ui_font(11.5, 600.0))
                            .color(theme.modal_text()),
                    )
                    .child(spacer())
                    .child(toggle_switch("il/pm/on", theme, gc.pickup_enabled, true, |s| {
                        let next = !s.client.global_chain.pickup_enabled;
                        s.client.global_chain.pickup_enabled = next;
                        s.proto.set_global_chain_param("pickup.enabled", json!(next));
                    })),
            )
            .child(
                row()
                    .w_full()
                    .gap(6.0)
                    .center_y()
                    .child(
                        text(tr("common.source"))
                            .font(theme.ui_font(10.5, 600.0))
                            .color(theme.modal_text_muted())
                            .w(48.0),
                    )
                    .child(skinned_button(
                        "il/pm/src-prev",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        None,
                        Some("<"),
                        Some(24.0),
                        24.0,
                        10.0,
                        false,
                        move |s| {
                            let next = (src_cur - 1).rem_euclid(src_len as i32);
                            s.client
                                .global_chain
                                .pickup_params
                                .insert("source".to_string(), next as f64);
                            s.proto.set_global_chain_param("pickup.source", json!(next));
                        },
                    ))
                    .child(
                        text(src_name)
                            .font(theme.ui_font(11.0, 500.0))
                            .color(theme.modal_text())
                            .truncate()
                            .grow(1.0)
                            .min_w(0.0),
                    )
                    .child(skinned_button(
                        "il/pm/src-next",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        None,
                        Some(">"),
                        Some(24.0),
                        24.0,
                        10.0,
                        false,
                        move |s| {
                            let next = (src_cur + 1).rem_euclid(src_len as i32);
                            s.client
                                .global_chain
                                .pickup_params
                                .insert("source".to_string(), next as f64);
                            s.proto.set_global_chain_param("pickup.source", json!(next));
                        },
                    )),
            )
            .child(
                row()
                    .w_full()
                    .gap(6.0)
                    .center_y()
                    .child(
                        text(tr("common.target"))
                            .font(theme.ui_font(10.5, 600.0))
                            .color(theme.modal_text_muted())
                            .w(48.0),
                    )
                    .child(skinned_button(
                        "il/pm/tgt-prev",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        None,
                        Some("<"),
                        Some(24.0),
                        24.0,
                        10.0,
                        false,
                        move |s| {
                            let next = (tgt_cur - 1).rem_euclid(tgt_len as i32);
                            s.client
                                .global_chain
                                .pickup_params
                                .insert("target".to_string(), next as f64);
                            s.proto.set_global_chain_param("pickup.target", json!(next));
                        },
                    ))
                    .child(
                        text(tgt_name)
                            .font(theme.ui_font(11.0, 500.0))
                            .color(theme.modal_text())
                            .truncate()
                            .grow(1.0)
                            .min_w(0.0),
                    )
                    .child(skinned_button(
                        "il/pm/tgt-next",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        None,
                        Some(">"),
                        Some(24.0),
                        24.0,
                        10.0,
                        false,
                        move |s| {
                            let next = (tgt_cur + 1).rem_euclid(tgt_len as i32);
                            s.client
                                .global_chain
                                .pickup_params
                                .insert("target".to_string(), next as f64);
                            s.proto.set_global_chain_param("pickup.target", json!(next));
                        },
                    )),
            )
            .child(
                row()
                    .w_full()
                    .justify_around()
                    .child(rotary_knob_editable(
                        s,
                        "il/pm/mix",
                        theme,
                        32.0,
                        pm_mix.clamp(0.0, 1.0) as f32,
                        1.0,
                        tr_upper("common.mix"),
                        &format!("{:.0}%", pm_mix * 100.0),
                        format!("{:.0}", pm_mix * 100.0),
                        None,
                        |s, n| {
                            s.client.global_chain.pickup_params.insert("mix".to_string(), n as f64);
                            s.proto.set_global_chain_param("pickup.mix", json!(n as f64));
                        },
                        |s, v| {
                            let m = (v / 100.0).clamp(0.0, 1.0);
                            s.client.global_chain.pickup_params.insert("mix".to_string(), m);
                            s.proto.set_global_chain_param("pickup.mix", json!(m));
                        },
                    ))
                    .child(rotary_knob_editable(
                        s,
                        "il/pm/out",
                        theme,
                        32.0,
                        ((pm_out + 12.0) / 24.0).clamp(0.0, 1.0) as f32,
                        0.5,
                        tr_upper("common.level"),
                        &format!("{:+.1}dB", pm_out),
                        format!("{:.1}", pm_out),
                        None,
                        |s, n| {
                            let db = (n as f64) * 24.0 - 12.0;
                            s.client.global_chain.pickup_params.insert("outputGain".to_string(), db);
                            s.proto.set_global_chain_param("pickup.outputGain", json!(db));
                        },
                        |s, v| {
                            let db = v.clamp(-12.0, 12.0);
                            s.client.global_chain.pickup_params.insert("outputGain".to_string(), db);
                            s.proto.set_global_chain_param("pickup.outputGain", json!(db));
                        },
                    )),
            );

        // Conversion response curve preview (RLC resonant peak shift between source & target)
        {
            let cw = 316.0_f32;
            let ch = 54.0_f32;
            let mut sh = Shape::new().view_box(cw, ch);
            sh = sh.line([0.0, ch * 0.5], [cw, ch * 0.5], 1.0, LineCap::Butt, theme.plot_grid());
            let f_src = gc
                .pickup_params
                .get("sourceResonance")
                .copied()
                .unwrap_or(3200.0)
                .clamp(1000.0, 9000.0);
            let f_tgt = gc
                .pickup_params
                .get("targetResonance")
                .copied()
                .unwrap_or(4600.0)
                .clamp(1000.0, 9000.0);
            let q_src = gc.pickup_params.get("sourceQ").copied().unwrap_or(2.2).clamp(0.5, 8.0);
            let q_tgt = gc.pickup_params.get("targetQ").copied().unwrap_or(2.6).clamp(0.5, 8.0);
            let rlc_db = |f: f64, fc: f64, q: f64| -> f64 {
                let r = f / fc;
                let denom = ((1.0 - r * r).powi(2) + (r / q).powi(2)).sqrt().max(1e-4);
                20.0 * (1.0 / denom).log10()
            };
            let mut p = Path::new();

            for i in 0..=48 {
                let t = i as f64 / 48.0;
                let f = (80.0_f64.ln() + t * (12000.0_f64.ln() - 80.0_f64.ln())).exp();
                let diff = (rlc_db(f, f_tgt, q_tgt) - rlc_db(f, f_src, q_src)) * pm_mix + pm_out * 0.25;
                let x = (t as f32) * cw;
                let y = (((18.0 - diff.clamp(-18.0, 18.0)) / 36.0) as f32) * ch;

                if i == 0 {
                    p = p.move_to([x, y]);
                } else {
                    p = p.line_to([x, y]);
                }
            }

            sh = sh.stroke_path(&p, 1.8, LineCap::Round, theme.accent());
            card = card.child(
                col()
                    .w_full()
                    .gap(2.0)
                    .child(
                        text(tr("app.conversionCurve80Hz12"))
                            .font(theme.ui_font(8.0, 700.0).tracking(0.6))
                            .color(theme.modal_text_muted()),
                    )
                    .child(
                        el().w_full()
                            .h(ch)
                            .radius(5.0)
                            .fill(theme.input())
                            .border(1.0, theme.modal_border())
                            .child(canvas(sh).w_full().h(ch)),
                    ),
            );
        }

        // Custom pickup design controls (source/target resonance & Q)
        card = card.child(skinned_button(
            "il/pm/custom-tog",
            theme,
            &s.assets,
            if s.pickup_custom_open {
                ButtonLook::Active
            } else {
                ButtonLook::Tool
            },
            Some("ui-sliders"),
            Some(tr("app.customPickupDesign")),
            None,
            22.0,
            9.5,
            false,
            |s| s.pickup_custom_open = !s.pickup_custom_open,
        ));

        if s.pickup_custom_open {
            let f_src = gc.pickup_params.get("sourceResonance").copied().unwrap_or(3200.0);
            let f_tgt = gc.pickup_params.get("targetResonance").copied().unwrap_or(4600.0);
            let q_src = gc.pickup_params.get("sourceQ").copied().unwrap_or(2.2);
            let q_tgt = gc.pickup_params.get("targetQ").copied().unwrap_or(2.6);
            card = card.child(
                row()
                    .w_full()
                    .justify_around()
                    .padding(6.0)
                    .radius(6.0)
                    .fill(theme.modal_bg_raised())
                    .border(1.0, theme.modal_border())
                    .child(rotary_knob_editable(
                        s,
                        "il/pm/srcf",
                        theme,
                        26.0,
                        ((f_src - 1000.0) / 8000.0).clamp(0.0, 1.0) as f32,
                        0.275,
                        tr("app.srcHz"),
                        &format!("{f_src:.0}"),
                        format!("{f_src:.0}"),
                        None,
                        |s, n| {
                            let v = 1000.0 + (n as f64) * 8000.0;
                            s.client.global_chain.pickup_params.insert("sourceResonance".into(), v);
                            s.proto.set_global_chain_param("pickup.sourceResonance", json!(v));
                        },
                        |s, v| {
                            let c = v.clamp(1000.0, 9000.0);
                            s.client.global_chain.pickup_params.insert("sourceResonance".into(), c);
                            s.proto.set_global_chain_param("pickup.sourceResonance", json!(c));
                        },
                    ))
                    .child(rotary_knob_editable(
                        s,
                        "il/pm/srcq",
                        theme,
                        26.0,
                        ((q_src - 0.5) / 7.5).clamp(0.0, 1.0) as f32,
                        0.22,
                        tr("app.srcQ"),
                        &format!("{q_src:.1}"),
                        format!("{q_src:.2}"),
                        None,
                        |s, n| {
                            let v = 0.5 + (n as f64) * 7.5;
                            s.client.global_chain.pickup_params.insert("sourceQ".into(), v);
                            s.proto.set_global_chain_param("pickup.sourceQ", json!(v));
                        },
                        |s, v| {
                            let c = v.clamp(0.5, 8.0);
                            s.client.global_chain.pickup_params.insert("sourceQ".into(), c);
                            s.proto.set_global_chain_param("pickup.sourceQ", json!(c));
                        },
                    ))
                    .child(rotary_knob_editable(
                        s,
                        "il/pm/tgtf",
                        theme,
                        26.0,
                        ((f_tgt - 1000.0) / 8000.0).clamp(0.0, 1.0) as f32,
                        0.45,
                        tr("app.tgtHz"),
                        &format!("{f_tgt:.0}"),
                        format!("{f_tgt:.0}"),
                        None,
                        |s, n| {
                            let v = 1000.0 + (n as f64) * 8000.0;
                            s.client.global_chain.pickup_params.insert("targetResonance".into(), v);
                            s.proto.set_global_chain_param("pickup.targetResonance", json!(v));
                        },
                        |s, v| {
                            let c = v.clamp(1000.0, 9000.0);
                            s.client.global_chain.pickup_params.insert("targetResonance".into(), c);
                            s.proto.set_global_chain_param("pickup.targetResonance", json!(c));
                        },
                    ))
                    .child(rotary_knob_editable(
                        s,
                        "il/pm/tgtq",
                        theme,
                        26.0,
                        ((q_tgt - 0.5) / 7.5).clamp(0.0, 1.0) as f32,
                        0.28,
                        tr("app.tgtQ"),
                        &format!("{q_tgt:.1}"),
                        format!("{q_tgt:.2}"),
                        None,
                        |s, n| {
                            let v = 0.5 + (n as f64) * 7.5;
                            s.client.global_chain.pickup_params.insert("targetQ".into(), v);
                            s.proto.set_global_chain_param("pickup.targetQ", json!(v));
                        },
                        |s, v| {
                            let c = v.clamp(0.5, 8.0);
                            s.client.global_chain.pickup_params.insert("targetQ".into(), c);
                            s.proto.set_global_chain_param("pickup.targetQ", json!(c));
                        },
                    )),
            );
        }

        // My Guitars (saved Pickup Match user effect presets — matches pickupMatchGlobal.ts)
        let saved_guitars: Vec<crate::model::EffectPresetInfo> = pm_info
            .map(|e| {
                e.presets
                    .iter()
                    .filter(|p| p.source == "user" || p.source == "custom")
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        let mut guitar_sec = col()
            .w_full()
            .gap(5.0)
            .pt(4.0)
            .child(el().w_full().h(1.0).fill(theme.modal_border()))
            .child(
                text(tr_upper("common.myGuitars"))
                    .font(theme.ui_font(9.0, 700.0).tracking(0.8))
                    .color(theme.modal_text_muted()),
            );

        for g in &saved_guitars {
            let g_params = g.parameters.clone();
            let g_id = g.id.clone();
            let g_name = g.name.clone();
            let g_name_del = g.name.clone();
            guitar_sec = guitar_sec.child(
                row()
                    .key(format!("il/pm/g/{}", g.id))
                    .w_full()
                    .px(8.0)
                    .py(4.0)
                    .gap(6.0)
                    .center_y()
                    .radius(5.0)
                    .fill(theme.modal_bg_raised())
                    .border(1.0, theme.modal_border())
                    .hover_border(theme.accent())
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| {
                        for (k, v) in &g_params {
                            s.client.global_chain.pickup_params.insert(k.clone(), *v);
                            s.proto.set_global_chain_param(&format!("pickup.{k}"), json!(*v));
                        }

                        s.client.set_toast(tr_args("app.loadedGuitar", &[("gName", &g_name)]));
                    })
                    .child(
                        text(g.name.as_str())
                            .font(theme.ui_font(11.0, 600.0))
                            .color(theme.modal_text())
                            .truncate()
                            .grow(1.0)
                            .min_w(0.0),
                    )
                    .child(skinned_button(
                        &format!("il/pm/gdel/{}", g.id),
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        Some("ui-trash"),
                        None,
                        Some(20.0),
                        20.0,
                        10.0,
                        false,
                        move |s| {
                            s.ask_confirm(
                                tr("app.deleteSavedGuitar"),
                                tr_args("pickup.deleteTheSavedSettingsFor", &[("name", &g_name_del)]),
                                tr("common.delete"),
                                crate::app_state::ConfirmAction::DeleteEffectPreset(
                                    crate::model_ext::GUID_PICKUP_MATCH.to_string(),
                                    g_id.clone(),
                                ),
                            );
                        },
                    )),
            );
        }

        guitar_sec = guitar_sec.child(
            row()
                .w_full()
                .gap(5.0)
                .center_y()
                .child(
                    row()
                        .grow(1.0)
                        .min_w(0.0)
                        .h(26.0)
                        .px(7.0)
                        .center_y()
                        .radius(5.0)
                        .fill(theme.input())
                        .border(1.0, theme.modal_border())
                        .child(
                            text_input(&s.pickup_guitar_name, theme.ui_font(10.5, 400.0))
                                .single_line()
                                .label(tr("app.guitarName"))
                                .placeholder(tr("pickup.guitarNameEGMy"), theme.modal_text_muted())
                                .color(theme.modal_text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| &mut s.pickup_guitar_name),
                        ),
                )
                .child(skinned_button(
                    "il/pm/gsave",
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    None,
                    Some(tr("common.save")),
                    None,
                    26.0,
                    10.0,
                    s.pickup_guitar_name.text.trim().is_empty(),
                    |s| {
                        let name = s.pickup_guitar_name.text.trim().to_string();

                        if !name.is_empty() {
                            s.proto.send(
                                "saveEffectPreset",
                                json!({
                                    "effectType": crate::model_ext::GUID_PICKUP_MATCH,
                                    "name": name,
                                    "parameters": s.client.global_chain.pickup_params,
                                }),
                            );
                            s.pickup_guitar_name = crate::text_field::TextEdit::new("");
                            s.client.set_toast(tr_args("app.savedGuitar", &[("name", &name)]));
                        }
                    },
                )),
        );
        card = card.child(guitar_sec);
    } else {
        if il.training_active {
            card = card.child(
                row()
                    .w_full()
                    .px(8.0)
                    .py(4.0)
                    .radius(5.0)
                    .fill(set_alpha(theme.warning(), 0.16))
                    .border(1.0, set_alpha(theme.warning(), 0.45))
                    .child(
                        text(tr("settings.trainingBypassActive"))
                            .font(theme.ui_font(10.0, 700.0))
                            .color(theme.warning()),
                    ),
            );
        }

        card = card.child(rows).child(skinned_button(
            "il/train",
            theme,
            &s.assets,
            ButtonLook::Primary,
            None,
            Some(tr("app.trainInputLevel")),
            None,
            28.0,
            11.5,
            false,
            |s| {
                s.input_levelling_flyout_open = false;
                s.input_levelling_name = crate::text_field::TextEdit::new("");
                s.input_levelling_desc = crate::text_field::TextEdit::new("");
                s.input_levelling_modal_open = true;
                s.proto.send("startInputLevellingTraining", json!({}));
            },
        ));
    }

    let (ax, ay) = anchored_popover_pos(s, "anchor/in-levelling", 340.0, 320.0, false, 16.0, 152.0);
    el().key("il/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(|s: &mut AppState| s.input_levelling_flyout_open = false)
        .child(card.absolute(ax, ay))
}

/// Input Level Training modal (`user-input-calibration-modal.html`).
pub fn build_input_levelling_modal_overlay(s: &AppState, theme: &Theme) -> El {
    let il = &s.client.ext.input_levelling;
    let has_capture = il.captured_peak_dbfs.is_finite() && il.captured_peak_dbfs > -90.0;
    let train_tile = |title: &str, value: String, sub: &str| {
        col()
            .grow(1.0)
            .min_w(0.0)
            .padding(10.0)
            .gap(4.0)
            .radius(8.0)
            .fill(theme.modal_bg_raised())
            .border(1.0, theme.modal_border())
            .child(
                text(title)
                    .font(theme.ui_font(9.0, 700.0).tracking(0.6))
                    .color(theme.modal_text_muted()),
            )
            .child(text(value).font(theme.title_font(16.0)).color(theme.accent()))
            .child(
                text(sub)
                    .font(theme.ui_font(9.5, 400.0))
                    .color(theme.modal_text_muted())
                    .w_full()
                    .wrap(),
            )
    };
    let live_str = if il.live_peak_dbfs.is_finite() && il.live_peak_dbfs > -115.0 {
        format!("{:.1} dBFS", il.live_peak_dbfs)
    } else {
        "—".to_string()
    };
    let cap_str = if has_capture {
        format!("{:.1} dBFS", il.captured_peak_dbfs)
    } else {
        "—".to_string()
    };
    let trim_str = if has_capture {
        format!("{:+.1} dB", il.recommended_trim_db)
    } else {
        "—".to_string()
    };
    let target_str = format!("{:.1} dBFS", il.target_peak_dbfs);
    let status_msg = if il.clipped {
        tr("app.inputClippedLowerYourAudio").to_string()
    } else if has_capture {
        tr_args(
            "settings.capturedSavingThisProfileWill",
            &[
                ("capturedPeakDbfs", &cap_str),
                ("recommendedTrimDb", &trim_str),
                ("targetPeakDbfs", &target_str),
            ],
        )
    } else {
        tr("audio.playYourLoudestPickingOr").to_string()
    };
    let card = col()
        .key("il-mod/card")
        .w(s.fit_w(500.0))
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
                .child(
                    text(tr("audio.inputLevelTraining"))
                        .font(theme.title_font(15.0))
                        .color(theme.modal_text()),
                )
                .child(spacer())
                .child(skinned_button(
                    "ilm/close",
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
                        s.input_levelling_modal_open = false;
                        s.proto.stop_input_levelling_training();
                    },
                )),
        )
        .child(
            text(tr("audio.playTheLoudestPickingOr"))
                .font(theme.ui_font(11.5, 400.0))
                .color(theme.modal_text_secondary())
                .w_full()
                .wrap(),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(train_tile(
                    tr_upper("common.livePeak"),
                    live_str,
                    tr("audio.rawInputBeforeAnyTrim"),
                ))
                .child(train_tile(
                    tr_upper("common.capturedPeak"),
                    cap_str,
                    tr("audio.peakHoldSavedIntoThis"),
                ))
                .child(train_tile(
                    tr_upper("common.recommendedTrim"),
                    trim_str,
                    tr("audio.appliedGloballyBeforeTheChain"),
                )),
        )
        .child(
            row()
                .w_full()
                .px(10.0)
                .py(8.0)
                .gap(10.0)
                .center_y()
                .radius(8.0)
                .fill(if il.clipped {
                    set_alpha(theme.error(), 0.16)
                } else {
                    theme.modal_bg_raised()
                })
                .border(
                    1.0,
                    if il.clipped {
                        theme.error()
                    } else {
                        theme.modal_border()
                    },
                )
                .child(
                    text(status_msg)
                        .font(theme.ui_font(10.5, if il.clipped { 600.0 } else { 500.0 }))
                        .color(if il.clipped {
                            theme.error()
                        } else {
                            theme.modal_text_secondary()
                        })
                        .w(0.0)
                        .grow(1.0)
                        .min_w(0.0)
                        .wrap(),
                )
                .child(skinned_button(
                    "ilm/reset",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    narrow_icon("ui-refresh"),
                    Some(tr("common.resetPeakHold")),
                    None,
                    26.0,
                    10.5,
                    false,
                    |s| {
                        s.proto.send("resetInputLevellingTraining", json!({}));
                    },
                )),
        )
        .child(
            col()
                .w_full()
                .gap(4.0)
                .child(
                    text(tr_upper("app.guitarProfileName"))
                        .font(theme.ui_font(9.5, 700.0).tracking(0.6))
                        .color(theme.modal_text_secondary()),
                )
                .child(
                    row()
                        .w_full()
                        .h(32.0)
                        .px(10.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.modal_border())
                        .child(
                            text_input(&s.input_levelling_name, theme.ui_font(12.0, 500.0))
                                .single_line()
                                .label(tr("app.guitarProfileName"))
                                .placeholder(tr("app.profileNameEGStrat"), theme.modal_text_muted())
                                .color(theme.modal_text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| &mut s.input_levelling_name),
                        ),
                ),
        )
        .child(
            col()
                .w_full()
                .gap(4.0)
                .child(
                    text(tr_upper("common.description"))
                        .font(theme.ui_font(9.5, 700.0).tracking(0.6))
                        .color(theme.modal_text_secondary()),
                )
                .child(
                    el().w_full()
                        .h(62.0)
                        .padding(8.0)
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.modal_border())
                        .child(
                            text_input(&s.input_levelling_desc, theme.ui_font(11.5, 400.0))
                                .label(tr("app.profileDescription"))
                                .placeholder(tr("app.optionalNotesEGInterface"), theme.modal_text_muted())
                                .color(theme.modal_text())
                                .w_full()
                                .h_full()
                                .on_edit(|s: &mut AppState| &mut s.input_levelling_desc),
                        ),
                ),
        )
        .child(
            row()
                .w_full()
                .justify_end()
                .gap(8.0)
                .child(skinned_button(
                    "ilm/cancel",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("common.cancel")),
                    None,
                    28.0,
                    11.5,
                    false,
                    |s| {
                        s.input_levelling_modal_open = false;
                        s.proto.stop_input_levelling_training();
                    },
                ))
                .child(skinned_button(
                    "ilm/save",
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    Some("ui-save"),
                    Some(tr("common.saveProfile")),
                    None,
                    28.0,
                    11.5,
                    s.input_levelling_name.text.trim().is_empty() || il.clipped || !has_capture,
                    |s| {
                        let name = s.input_levelling_name.text.trim().to_string();
                        let desc = s.input_levelling_desc.text.trim().to_string();
                        s.client.ext.input_levelling.save_succeeded = false;
                        s.proto.send(
                            "saveInputLevellingProfile",
                            json!({ "name": name, "description": desc }),
                        );
                    },
                )),
        );

    el().key("il-mod/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0xB3000000))
        .on_press(|s: &mut AppState| {
            s.input_levelling_modal_open = false;
            s.proto.stop_input_levelling_training();
        })
        .child(card)
}

/// Global Gate Settings + Noise Floor Learn flyout (`gateSettings.ts`).
pub fn build_gate_settings_flyout_overlay(s: &AppState, theme: &Theme) -> El {
    let gc = &s.client.global_chain;
    let gl = &s.client.ext.gate_learn;
    let listening = gl.state == "listening" && gl.scope == "global";
    let meter_w = s.fit_w(340.0) - 28.0;
    let min_db = -80.0_f64;
    let max_db = 0.0_f64;
    let db_to_x = |db: f64| -> f32 { (((db - min_db) / (max_db - min_db)).clamp(0.0, 1.0) as f32) * meter_w };
    let has_floor =
        gl.scope == "global" && gl.noise_floor_db > -119.0 && (gl.state == "done" || gl.state == "listening");
    let floor_w = if has_floor { db_to_x(gl.noise_floor_db) } else { 0.0 };
    let thr_x = db_to_x(gc.gate_threshold_db);
    let close_x = db_to_x(gc.gate_threshold_db - gc.gate_hysteresis_db.abs());
    let live_w = if listening { db_to_x(gl.level_db) } else { 0.0 };
    let prog_w = if listening {
        (gl.progress.clamp(0.0, 1.0) as f32) * meter_w
    } else {
        0.0
    };

    let learn_status_msg = if listening {
        tr_args(
            "app.listeningMuteStrings",
            &[("progress", &format!("{:.0}", gl.progress * 100.0))],
        )
    } else if gl.state == "done" && gl.scope == "global" {
        tr_args(
            "app.noiseFloorDbThresholdDb",
            &[
                ("noiseFloorDb", &format!("{:.0}", gl.noise_floor_db)),
                ("thresholdDb", &format!("{:.0}", gl.threshold_db)),
            ],
        )
    } else if gl.state == "failed" && gl.scope == "global" {
        match gl.reason.as_str() {
            "playing" => tr("app.guitarSignalDetectedMuteStrings").to_string(),
            "noSignal" => tr("app.noInputSignalDetected").to_string(),
            "notFound" => tr("app.gateNodeNotFound").to_string(),
            other => tr_args("common.learnFailed", &[("other", &other)]),
        }
    } else {
        tr("app.muteStringsAndClickLearn").to_string()
    };

    let is_swell = gc.gate_mode >= 1;
    // Read Noise Gate parameter specs dynamically from the engine catalog (fallback to NoiseGateEffect.h).
    let gate_spec = |key: &str, fb_min: f64, fb_max: f64, fb_def: f64| -> (f64, f64, f64) {
        s.client
            .find_effect_type(crate::model_ext::GUID_DYNAMICS_GATE)
            .and_then(|e| e.parameters.iter().find(|p| p.key == key))
            .map(|p| (p.min_value, p.max_value, p.default_value))
            .unwrap_or((fb_min, fb_max, fb_def))
    };
    let (swell_min, swell_max, swell_def) = gate_spec("swell", 50.0, 4000.0, 800.0);
    let (thr_min, thr_max, thr_def) = gate_spec("threshold", -80.0, 0.0, -60.0);
    let (att_min, att_max, att_def) = gate_spec("attack", 0.1, 50.0, 1.0);
    let (hold_min, hold_max, hold_def) = gate_spec("hold", 0.0, 500.0, 50.0);
    let (rel_min, rel_max, rel_def) = gate_spec("release", 1.0, 500.0, 50.0);
    let (hyst_min, hyst_max, hyst_def) = gate_spec("hysteresis", 0.0, 24.0, 4.0);
    let (rng_min, rng_max, rng_def) = gate_spec("range", -90.0, 0.0, -90.0);
    let swell_to_norm = |ms: f64| -> f32 {
        let clamped = ms.clamp(swell_min, swell_max);
        ((clamped.ln() - swell_min.ln()) / (swell_max.ln() - swell_min.ln())).clamp(0.0, 1.0) as f32
    };
    let norm_to_swell = move |n: f32| -> f64 {
        (swell_min.ln() + (n.clamp(0.0, 1.0) as f64) * (swell_max.ln() - swell_min.ln()))
            .exp()
            .clamp(swell_min, swell_max)
    };

    let mut meter = el()
        .w(meter_w)
        .h(18.0)
        .radius(6.0)
        .fill(set_alpha(Color::BLACK, 0.28))
        .border(1.0, theme.border())
        .clip_rounded(6.0);

    if has_floor && floor_w > 0.5 {
        meter = meter.child(el().absolute(0.0, 0.0).w(floor_w).h(18.0).fill(argb(0x5AE8A050)));
    }

    if thr_x > close_x {
        meter = meter.child(
            el().absolute(close_x, 0.0)
                .w((thr_x - close_x).max(1.0))
                .h(18.0)
                .fill(set_alpha(theme.accent(), 0.24)),
        );
    }

    meter = meter.child(
        el().absolute((thr_x - 1.0).clamp(0.0, (meter_w - 2.0).max(0.0)), 0.0)
            .w(2.0)
            .h(18.0)
            .fill(theme.accent()),
    );

    if listening {
        meter = meter
            .child(
                el().absolute(0.0, 3.0)
                    .w(live_w)
                    .h(12.0)
                    .radius(2.0)
                    .fill(argb(0x80F0F0F8)),
            )
            .child(el().absolute(0.0, 16.0).w(prog_w).h(2.0).fill(theme.text()));
    }

    let card = col()
        .key("gate-fly/card")
        .w(s.fit_w(340.0))
        .max_h(s.dialog_room())
        .scroll(ScrollSpec::default())
        .padding(14.0)
        .gap(10.0)
        .radius(10.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(10.0, 28.0, argb(0x88000000))
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    text(tr("common.noiseGate"))
                        .font(theme.title_font(13.5))
                        .color(theme.modal_text()),
                )
                .child(spacer())
                .child(toggle_switch("gf/on", theme, gc.gate_enabled, true, |s| {
                    s.client.global_chain.gate_enabled = !s.client.global_chain.gate_enabled;
                    let on = s.client.global_chain.gate_enabled;
                    s.proto.set_global_chain_param("gate.enabled", json!(on));
                })),
        )
        .child(
            col()
                .w_full()
                .gap(4.0)
                .child(meter)
                .child(
                    row()
                        .w_full()
                        .child(
                            text("−80 dB")
                                .font(theme.ui_font(9.0, 500.0))
                                .color(theme.modal_text_muted()),
                        )
                        .child(spacer())
                        .child(
                            text("0 dB")
                                .font(theme.ui_font(9.0, 500.0))
                                .color(theme.modal_text_muted()),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(8.0)
                        .pt(2.0)
                        .child(skinned_button(
                            "gf/learn",
                            theme,
                            &s.assets,
                            if listening {
                                ButtonLook::Unsaved
                            } else {
                                ButtonLook::Edged
                            },
                            None,
                            Some(if listening {
                                tr("common.cancel")
                            } else {
                                tr("common.learn")
                            }),
                            None,
                            24.0,
                            10.5,
                            false,
                            move |s| {
                                if listening {
                                    s.proto.gate_learn("cancel", "global", "global_gate");
                                } else {
                                    if !s.client.global_chain.gate_enabled {
                                        s.client.global_chain.gate_enabled = true;
                                        s.proto.set_global_chain_param("gate.enabled", json!(true));
                                    }

                                    s.proto.gate_learn("start", "global", "global_gate");
                                }
                            },
                        ))
                        .child(
                            text(learn_status_msg)
                                .font(theme.ui_font(10.5, 500.0))
                                .color(if gl.state == "failed" && gl.scope == "global" {
                                    theme.error()
                                } else {
                                    theme.modal_text_secondary()
                                })
                                .truncate()
                                .grow(1.0)
                                .min_w(0.0),
                        ),
                ),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .gap(10.0)
                .child(
                    col()
                        .gap(4.0)
                        .child(
                            text(tr_upper("common.mode"))
                                .font(theme.ui_font(8.5, 700.0).tracking(0.6))
                                .color(theme.modal_text_muted()),
                        )
                        .child(segmented(
                            "gf/mode",
                            theme,
                            &[tr("common.gate2").to_string(), tr("app.swell").to_string()],
                            Some(if is_swell { 1 } else { 0 }),
                            26.0,
                            |s, idx| {
                                let m = if idx == 1 { 1 } else { 0 };
                                s.client.global_chain.gate_mode = m;
                                s.proto.set_global_chain_param("gate.mode", json!(m));
                            },
                        )),
                )
                .child(spacer())
                .child(
                    rotary_knob_editable(
                        s,
                        "gf/swell",
                        theme,
                        32.0,
                        swell_to_norm(gc.gate_swell_ms),
                        swell_to_norm(swell_def),
                        tr_upper("app.swell"),
                        &format!("{:.0}ms", gc.gate_swell_ms),
                        format!("{:.0}", gc.gate_swell_ms),
                        None,
                        move |s, norm| {
                            let ms = norm_to_swell(norm).round();
                            s.client.global_chain.gate_swell_ms = ms;
                            s.proto.set_global_chain_param("gate.swell", json!(ms));
                        },
                        move |s, v| {
                            let ms = v.clamp(swell_min, swell_max).round();
                            s.client.global_chain.gate_swell_ms = ms;
                            s.proto.set_global_chain_param("gate.swell", json!(ms));
                        },
                    )
                    .opacity(if is_swell { 1.0 } else { 0.45 }),
                ),
        )
        .child(
            row()
                .w_full()
                .justify_around()
                .child(rotary_knob_editable(
                    s,
                    "gf/thresh",
                    theme,
                    34.0,
                    ((gc.gate_threshold_db - thr_min) / (thr_max - thr_min).max(1e-6)).clamp(0.0, 1.0) as f32,
                    ((thr_def - thr_min) / (thr_max - thr_min).max(1e-6)).clamp(0.0, 1.0) as f32,
                    tr_upper("app.threshold2"),
                    &format!("{:.0} dB", gc.gate_threshold_db),
                    format!("{:.0}", gc.gate_threshold_db),
                    None,
                    move |s, norm| {
                        let db = (thr_min + (norm as f64) * (thr_max - thr_min)).clamp(thr_min, thr_max);
                        s.client.global_chain.gate_threshold_db = db;
                        s.proto.set_global_chain_param("gate.threshold", json!(db));
                    },
                    move |s, v| {
                        let db = v.clamp(thr_min, thr_max);
                        s.client.global_chain.gate_threshold_db = db;
                        s.proto.set_global_chain_param("gate.threshold", json!(db));
                    },
                ))
                .child(
                    rotary_knob_editable(
                        s,
                        "gf/attack",
                        theme,
                        32.0,
                        ((gc.gate_attack_ms - att_min) / (att_max - att_min).max(1e-6)).clamp(0.0, 1.0) as f32,
                        ((att_def - att_min) / (att_max - att_min).max(1e-6)).clamp(0.0, 1.0) as f32,
                        tr("app.attack"),
                        &format!("{:.1}ms", gc.gate_attack_ms),
                        format!("{:.1}", gc.gate_attack_ms),
                        None,
                        move |s, norm| {
                            let ms = (att_min + (norm as f64) * (att_max - att_min)).clamp(att_min, att_max);
                            s.client.global_chain.gate_attack_ms = ms;
                            s.proto.set_global_chain_param("gate.attack", json!(ms));
                        },
                        move |s, v| {
                            let ms = v.clamp(att_min, att_max);
                            s.client.global_chain.gate_attack_ms = ms;
                            s.proto.set_global_chain_param("gate.attack", json!(ms));
                        },
                    )
                    .opacity(if is_swell { 0.45 } else { 1.0 }),
                )
                .child(rotary_knob_editable(
                    s,
                    "gf/hold",
                    theme,
                    32.0,
                    ((gc.gate_hold_ms - hold_min) / (hold_max - hold_min).max(1e-6)).clamp(0.0, 1.0) as f32,
                    ((hold_def - hold_min) / (hold_max - hold_min).max(1e-6)).clamp(0.0, 1.0) as f32,
                    tr("app.hold"),
                    &format!("{:.0}ms", gc.gate_hold_ms),
                    format!("{:.0}", gc.gate_hold_ms),
                    None,
                    move |s, norm| {
                        let ms = (hold_min + (norm as f64) * (hold_max - hold_min)).clamp(hold_min, hold_max);
                        s.client.global_chain.gate_hold_ms = ms;
                        s.proto.set_global_chain_param("gate.hold", json!(ms));
                    },
                    move |s, v| {
                        let ms = v.clamp(hold_min, hold_max);
                        s.client.global_chain.gate_hold_ms = ms;
                        s.proto.set_global_chain_param("gate.hold", json!(ms));
                    },
                ))
                .child(rotary_knob_editable(
                    s,
                    "gf/rel",
                    theme,
                    32.0,
                    ((gc.gate_release_ms - rel_min) / (rel_max - rel_min).max(1e-6)).clamp(0.0, 1.0) as f32,
                    ((rel_def - rel_min) / (rel_max - rel_min).max(1e-6)).clamp(0.0, 1.0) as f32,
                    tr_upper("app.release"),
                    &format!("{:.0}ms", gc.gate_release_ms),
                    format!("{:.0}", gc.gate_release_ms),
                    None,
                    move |s, norm| {
                        let ms = (rel_min + (norm as f64) * (rel_max - rel_min)).clamp(rel_min, rel_max);
                        s.client.global_chain.gate_release_ms = ms;
                        s.proto.set_global_chain_param("gate.release", json!(ms));
                    },
                    move |s, v| {
                        let ms = v.clamp(rel_min, rel_max);
                        s.client.global_chain.gate_release_ms = ms;
                        s.proto.set_global_chain_param("gate.release", json!(ms));
                    },
                )),
        )
        .child(
            col()
                .w_full()
                .gap(6.0)
                .pt(4.0)
                .child(el().w_full().h(1.0).fill(theme.modal_border()))
                .child(
                    text(tr_upper("common.advanced"))
                        .font(theme.ui_font(8.5, 700.0).tracking(0.8))
                        .color(theme.modal_text_muted()),
                )
                .child(
                    row()
                        .w_full()
                        .justify_around()
                        .center_y()
                        .child(rotary_knob_editable(
                            s,
                            "gf/hyst",
                            theme,
                            30.0,
                            ((gc.gate_hysteresis_db - hyst_min) / (hyst_max - hyst_min).max(1e-6)).clamp(0.0, 1.0)
                                as f32,
                            ((hyst_def - hyst_min) / (hyst_max - hyst_min).max(1e-6)).clamp(0.0, 1.0) as f32,
                            tr("app.hysteresis"),
                            &format!("{:.1}dB", gc.gate_hysteresis_db),
                            format!("{:.1}", gc.gate_hysteresis_db),
                            None,
                            move |s, norm| {
                                let db = (hyst_min + (norm as f64) * (hyst_max - hyst_min)).clamp(hyst_min, hyst_max);
                                s.client.global_chain.gate_hysteresis_db = db;
                                s.proto.set_global_chain_param("gate.hysteresis", json!(db));
                            },
                            move |s, v| {
                                let db = v.clamp(hyst_min, hyst_max);
                                s.client.global_chain.gate_hysteresis_db = db;
                                s.proto.set_global_chain_param("gate.hysteresis", json!(db));
                            },
                        ))
                        .child(rotary_knob_editable(
                            s,
                            "gf/range",
                            theme,
                            30.0,
                            ((gc.gate_range_db - rng_min) / (rng_max - rng_min).max(1e-6)).clamp(0.0, 1.0) as f32,
                            ((rng_def - rng_min) / (rng_max - rng_min).max(1e-6)).clamp(0.0, 1.0) as f32,
                            tr("app.range"),
                            &format!("{:.0}dB", gc.gate_range_db),
                            format!("{:.0}", gc.gate_range_db),
                            None,
                            move |s, norm| {
                                let db = (rng_min + (norm as f64) * (rng_max - rng_min)).clamp(rng_min, rng_max);
                                s.client.global_chain.gate_range_db = db;
                                s.proto.set_global_chain_param("gate.range", json!(db));
                            },
                            move |s, v| {
                                let db = v.clamp(rng_min, rng_max);
                                s.client.global_chain.gate_range_db = db;
                                s.proto.set_global_chain_param("gate.range", json!(db));
                            },
                        ))
                        .child(
                            col()
                                .items_center()
                                .gap(4.0)
                                .child(
                                    text(tr("app.stereoLink"))
                                        .font(theme.ui_font(8.5, 700.0))
                                        .color(theme.modal_text_muted()),
                                )
                                .child(toggle_switch("gf/slink", theme, gc.gate_stereo_link, false, |s| {
                                    let next = !s.client.global_chain.gate_stereo_link;
                                    s.client.global_chain.gate_stereo_link = next;
                                    s.proto.set_global_chain_param("gate.stereoLink", json!(next));
                                })),
                        ),
                ),
        )
        .child(row().w_full().justify_end().pt(2.0).child(skinned_button(
            "gf/reset",
            theme,
            &s.assets,
            ButtonLook::Tool,
            None,
            Some(tr("settings.resetToDefaults")),
            None,
            24.0,
            10.0,
            false,
            |s| {
                let gc = &mut s.client.global_chain;
                gc.gate_threshold_db = -60.0;
                gc.gate_attack_ms = 1.0;
                gc.gate_hold_ms = 50.0;
                gc.gate_release_ms = 50.0;
                gc.gate_hysteresis_db = 4.0;
                gc.gate_range_db = -80.0;
                gc.gate_stereo_link = true;
                gc.gate_mode = 0;
                gc.gate_swell_ms = 800.0;
                s.proto.set_global_chain_param("gate.threshold", json!(-60.0));
                s.proto.set_global_chain_param("gate.attack", json!(1.0));
                s.proto.set_global_chain_param("gate.hold", json!(50.0));
                s.proto.set_global_chain_param("gate.release", json!(50.0));
                s.proto.set_global_chain_param("gate.hysteresis", json!(4.0));
                s.proto.set_global_chain_param("gate.range", json!(-80.0));
                s.proto.set_global_chain_param("gate.stereoLink", json!(true));
                s.proto.set_global_chain_param("gate.mode", json!(0));
                s.proto.set_global_chain_param("gate.swell", json!(800.0));
            },
        )));

    let (ax, ay) = anchored_popover_pos(s, "anchor/gate-cfg", 344.0, 380.0, false, 112.0, 152.0);
    el().key("gate-fly/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(|s: &mut AppState| s.gate_settings_flyout_open = false)
        .child(card.absolute(ax, ay))
}

fn output_status_available() -> [(&'static str, &'static str, &'static str); 10] {
    [
        ("peak", tr("common.peakAvg"), tr("audio.outputPeakLevelInDbfs")),
        ("rms", tr("common.rmsAvg"), tr("effects.outputRmsLevelAfterThe")),
        ("headroom", tr("common.headroomAvg"), tr("effects.outputRoomLeftBelow0")),
        (
            "momentary",
            tr("common.momentary"),
            tr("effects.momentaryLoudnessTheLast400"),
        ),
        (
            "shortTerm",
            tr("common.shortTerm"),
            tr("effects.shortTermLoudnessTheLast"),
        ),
        (
            "integrated",
            tr("common.integrated"),
            tr("effects.integratedLoudnessSinceThisReadout"),
        ),
        (
            "dspLoad",
            tr("effects.dspLoadAvg"),
            tr("effects.processingTimeAsAShare"),
        ),
        ("dspPeak", tr("common.loadPeak"), tr("app.heaviestSingleBlockInThe")),
        (
            "processing",
            tr("common.processingAvg"),
            tr("effects.processingTimePerBlockFor"),
        ),
        ("latency", tr("common.latency"), tr("effects.delayTheWholeChainAdds")),
    ]
}

const OUTPUT_STATUS_DEFAULTS: &[&str] = &["dspLoad", "dspPeak", "latency", "peak", "rms"];

pub fn output_status_shown_items(s: &AppState) -> Vec<String> {
    if let Some(arr) = s
        .client
        .ext
        .app_settings
        .get(app_config::UI_OUTPUT_STATUS_ITEMS)
        .and_then(|v| v.as_array())
    {
        let mut out = Vec::new();

        for v in arr {
            if let Some(id) = v.as_str()
                && output_status_available().iter().any(|(k, _, _)| *k == id)
                && !out.iter().any(|x: &String| x == id)
            {
                out.push(id.to_string());
            }
        }

        return out;
    }

    OUTPUT_STATUS_DEFAULTS.iter().map(|s| (*s).to_string()).collect()
}

fn output_status_shows_loudness(items: &[String]) -> bool {
    items
        .iter()
        .any(|id| matches!(id.as_str(), "momentary" | "shortTerm" | "integrated"))
}

/// Output DSP Status flyout (`outputStatus.ts` + `dspStatusReadout.ts` — customisable tiles with 500 ms display smoothing).
pub fn build_output_status_flyout_overlay(s: &AppState, theme: &Theme) -> El {
    let sm = &s.client.ext.output_status_smoothed;
    let use_sm = sm.updated_at.is_some();
    let o_live = &s.levels().output;
    let dp_live = s.dsp_perf();
    let peak_db = if use_sm { sm.peak_db } else { o_live.peak_db };
    let rms_db = if use_sm { sm.rms_db } else { o_live.rms_db };
    let dsp_load = if use_sm {
        sm.dsp_load_percent
    } else {
        dp_live.dsp_load_percent
    };
    let dsp_peak = if use_sm {
        sm.peak_dsp_load_percent
    } else {
        dp_live.peak_dsp_load_percent
    };
    let proc_us = if use_sm {
        sm.total_processing_us
    } else {
        dp_live.total_processing_us
    };
    let lat_samp = if use_sm {
        sm.total_latency_samples
    } else {
        dp_live.total_latency_samples
    };
    let sr = if use_sm { sm.sample_rate } else { dp_live.sample_rate };
    let mom = if use_sm {
        sm.momentary
    } else {
        dp_live.output_loudness.momentary
    };
    let st = if use_sm {
        sm.short_term
    } else {
        dp_live.output_loudness.short_term
    };
    let integ = if use_sm {
        sm.integrated
    } else {
        dp_live.output_loudness.integrated
    };
    let lat_ms = if sr > 0.0 { (lat_samp as f64 / sr) * 1000.0 } else { 0.0 };

    let shown = output_status_shown_items(s);
    let format_val = |id: &str| -> String {
        match id {
            "peak" => {
                if peak_db <= -119.5 {
                    "-∞ dB".into()
                } else {
                    format!("{peak_db:.1} dBFS")
                }
            }
            "rms" => {
                if rms_db <= -119.5 {
                    "-∞ dB".into()
                } else {
                    format!("{rms_db:.1} dBFS")
                }
            }
            "headroom" => {
                if !peak_db.is_finite() || peak_db <= -119.5 {
                    "∞ dB".into()
                } else {
                    format!("{:.1} dB", -peak_db)
                }
            }
            "momentary" => crate::model_ext::LoudnessReading::fmt_lufs(mom),
            "shortTerm" => crate::model_ext::LoudnessReading::fmt_lufs(st),
            "integrated" => crate::model_ext::LoudnessReading::fmt_lufs(integ),
            "dspLoad" => format!("{dsp_load:.1}%"),
            "dspPeak" => format!("{dsp_peak:.1}%"),
            "processing" => format!("{proc_us:.0} µs"),
            "latency" => {
                if sr > 0.0 {
                    format!(
                        "{lat_samp} smp{}",
                        tr_args("common.ms", &[("sampleRate", &format!("{lat_ms:.2}"))])
                    )
                } else {
                    format!("{lat_samp} smp")
                }
            }
            _ => "—".into(),
        }
    };

    let unshown: Vec<(&'static str, &'static str)> = output_status_available()
        .iter()
        .filter(|(k, _, _)| !shown.iter().any(|x| x == k))
        .map(|(k, lbl, _)| (*k, *lbl))
        .collect();

    let mut tile_els: Vec<El> = Vec::new();

    for id in &shown {
        let (lbl, tip) = output_status_available()
            .iter()
            .find(|(k, _, _)| *k == id.as_str())
            .map(|(_, l, t)| (*l, *t))
            .unwrap_or((id.as_str(), ""));
        let val = format_val(id);
        let id_rm = id.clone();
        tile_els.push(
            col()
                .key(format!("out-stat/t/{id}"))
                .w(0.0)
                .grow(1.0)
                .min_w(0.0)
                .padding(8.0)
                .gap(3.0)
                .radius(6.0)
                .fill(theme.modal_bg_raised())
                .border(1.0, theme.modal_border())
                .help(tip)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(4.0)
                        .child(
                            text(lbl.to_uppercase())
                                .font(theme.ui_font(8.0, 700.0).tracking(0.5))
                                .color(theme.modal_text_muted())
                                .truncate()
                                .grow(1.0)
                                .min_w(0.0),
                        )
                        .child(
                            el().key(format!("out-stat/rm/{id}"))
                                .role("button")
                                .focusable(true)
                                .size(14.0, 14.0)
                                .center()
                                .radius(3.0)
                                .hover_fill(set_alpha(theme.modal_text(), 0.12))
                                .cursor(Cursor::Pointer)
                                .help(tr("common.hideMetric"))
                                .on_press(move |s: &mut AppState| {
                                    let mut next = output_status_shown_items(s);
                                    next.retain(|x| x != &id_rm);

                                    if !output_status_shows_loudness(&next) {
                                        s.proto.stop_loudness_watch(1);
                                    }

                                    s.proto.set_app_setting(
                                        &mut s.client,
                                        app_config::UI_OUTPUT_STATUS_ITEMS,
                                        json!(next),
                                    );
                                })
                                .child(icon_el(&s.assets, "ui-close", 8.0, theme.modal_text_muted())),
                        ),
                )
                .child(
                    text(val)
                        .font(theme.ui_font(12.0, 700.0))
                        .color(theme.modal_text())
                        .truncate(),
                ),
        );
    }

    if !unshown.is_empty() {
        let mut add_items: Vec<DropdownItem> = Vec::new();
        let mut add_keys: Vec<Option<String>> = Vec::new();
        let groups: [(&str, &[&str]); 3] = [
            (tr("common.level"), &["peak", "rms", "headroom"]),
            (tr("common.loudness"), &["momentary", "shortTerm", "integrated"]),
            (
                tr("app.engineLatency"),
                &["dspLoad", "dspPeak", "processing", "latency"],
            ),
        ];
        let mut placed: Vec<&str> = Vec::new();

        for (gname, gkeys) in groups {
            let group_entries: Vec<(&str, &str)> = unshown.iter().copied().filter(|(k, _)| gkeys.contains(k)).collect();

            if !group_entries.is_empty() {
                add_items.push(DropdownItem::header(gname));
                add_keys.push(None);

                for (k, lbl) in group_entries {
                    add_items.push(DropdownItem::new(lbl, false));
                    add_keys.push(Some(k.to_string()));
                    placed.push(k);
                }
            }
        }

        let rest: Vec<(&str, &str)> = unshown.iter().copied().filter(|(k, _)| !placed.contains(k)).collect();

        if !rest.is_empty() {
            add_items.push(DropdownItem::header(tr("common.other")));
            add_keys.push(None);

            for (k, lbl) in rest {
                add_items.push(DropdownItem::new(lbl, false));
                add_keys.push(Some(k.to_string()));
            }
        }

        tile_els.push(el().w(0.0).grow(1.0).min_w(0.0).child(dropdown(
            "out-stat/add",
            s,
            theme,
            tr("app.add"),
            None,
            46.0,
            add_items,
            move |s, idx| {
                if let Some(Some(key)) = add_keys.get(idx) {
                    let mut next = output_status_shown_items(s);

                    if !next.iter().any(|x| x == key) {
                        next.push(key.clone());

                        if output_status_shows_loudness(&next) {
                            s.proto.watch_loudness("output", "");
                        }

                        s.proto
                            .set_app_setting(&mut s.client, app_config::UI_OUTPUT_STATUS_ITEMS, json!(next));
                    }
                }
            },
        )));
    }

    let mut tiles_grid = col().w_full().gap(6.0);
    let mut iter = tile_els.into_iter();

    loop {
        let mut r = row().w_full().gap(6.0);
        let mut count = 0usize;

        for _ in 0..3 {
            if let Some(tile) = iter.next() {
                r = r.child(tile);
                count += 1;
            }
        }

        if count == 0 {
            break;
        }

        for _ in count..3 {
            r = r.child(el().w(0.0).grow(1.0).min_w(0.0));
        }

        tiles_grid = tiles_grid.child(r);
    }

    let card = col()
        .key("out-stat/card")
        .w(s.fit_w(356.0))
        .max_h(s.dialog_room())
        .scroll(ScrollSpec::default())
        .padding(14.0)
        .gap(10.0)
        .radius(10.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(10.0, 28.0, argb(0x88000000))
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    text(tr_upper("common.output"))
                        .font(theme.ui_font(10.0, 700.0).tracking(0.8))
                        .color(theme.modal_text_muted()),
                )
                .child(spacer())
                .child(if o_live.clipped {
                    text(tr_upper("common.clip"))
                        .font(theme.ui_font(10.0, 700.0))
                        .color(theme.error())
                } else {
                    el()
                }),
        )
        .child(tiles_grid);

    let x = (s.viewport[0] - 372.0).max(8.0);
    let (ax, ay) = anchored_popover_pos(s, "anchor/out-status", 360.0, 320.0, false, x, 152.0);
    el().key("out-stat/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(|s: &mut AppState| {
            s.output_status_flyout_open = false;
            s.proto.stop_loudness_watch(1);
        })
        .child(card.absolute(ax, ay))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_preset_keys_fit_the_room_between_the_knobs() {
        for sharing in [false, true] {
            for viewport_w in [1100.0_f32, 1440.0] {
                for room in 285..750 {
                    let keys = PresetKeys::that_fit(room as f32, viewport_w, sharing);
                    assert!(
                        keys.estimated_width(sharing) <= room as f32 + 0.1,
                        "vp={viewport_w} room={room} sharing={sharing}: {keys:?} w={}",
                        keys.estimated_width(sharing)
                    );
                }
            }
        }
    }

    #[test]
    fn the_labels_go_first_and_then_the_dividers() {
        let shown = [(700.0, 1440.0), (600.0, 1280.0), (400.0, 1280.0), (290.0, 1280.0)]
            .map(|(room, vp)| PresetKeys::that_fit(room, vp, true))
            .map(|k| (k.essential_labels, k.labels, k.dividers));
        assert_eq!(
            shown,
            [
                (true, true, true),
                (false, true, true),
                (false, false, true),
                (false, false, false),
            ]
        );
    }
}

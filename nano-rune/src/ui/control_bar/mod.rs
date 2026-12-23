mod gate_flyout;
mod input_flyouts;
mod input_levelling_flyout;
mod output_status;
mod pickup_match_tab;
mod preset_menus;
mod preset_pill;
mod save_modal;
mod save_modal_tabs;
mod unsaved_and_update;
mod wide_bar;
mod wide_bar_sections;

pub use gate_flyout::build_gate_settings_flyout_overlay;
pub use input_flyouts::{
    build_input_levelling_modal_overlay, build_input_mode_flyout_overlay, build_other_input_hint_overlay,
};
pub use input_levelling_flyout::build_input_levelling_flyout_overlay;
use output_status::output_status_shows_loudness;
pub use output_status::{build_output_status_flyout_overlay, output_status_shown_items};
pub(crate) use preset_menus::find_folder_for_preset;
use preset_menus::*;
pub use preset_menus::{build_new_preset_menu_overlay, build_preset_extra_menu_overlay, open_save_modal};
use preset_pill::*;
pub use preset_pill::{build_controls_sheet_overlay, build_preset_pill};
pub use save_modal::build_save_preset_modal_overlay;
pub use unsaved_and_update::{build_unsaved_changes_modal_overlay, build_update_modal_overlay};
pub use wide_bar::build_wide_control_bar;

use crate::app_config;
use crate::app_state::{AppState, DropdownItem, PendingPresetAction};
use crate::i18n::{tr, tr_args, tr_upper};
use crate::model::{LevelReading, TelemetryState};
use crate::name_order::compare_names;
use crate::theme::{Theme, apply_control_box, argb, backdrop_layers, set_alpha, visible};
use crate::ui::fit_row::narrow_icon;
use crate::ui::widgets::{
    ButtonLook, anchored_popover_pos, control_bar_knob_editable, dressed, icon_dropdown, icon_el, icon_rect_el,
    level_meter, mini_toggle_switch, record_anchor, rotary_knob_editable, skinned_button, toggle_switch,
    with_midi_learn,
};
use crate::ui_shared;
use rune::{
    Align, Color, Cursor, El, LineCap, Link, Path, ScrollSpec, Shape, Span, canvas, col, el, rich, row, spacer, text,
    text_input,
};
use serde_json::json;

/// Whether the theme draws its tool keys with a box of their own. Where it leaves them bare, a
/// button that must read as one keeps the plain box.
pub(crate) fn tool_key_has_box(theme: &Theme) -> bool {
    let key = &theme.skin.keys.tool;
    let backdrop = &theme.skin.backdrops.key_tool;
    key.drawn
        && (visible(key.box_.fill_top)
            || visible(backdrop.colour)
            || !backdrop.layers.is_empty()
            || (key.box_.border > 0.0 && visible(key.box_.border_colour)))
}

/// PUBLISH's tooltip: what it does, or that it needs an account first.
fn publish_hint(s: &AppState) -> &'static str {
    if s.is_signed_in_to_sharing() {
        tr("presets.publishThisPresetToTone")
    } else {
        tr("presets.signInToToneSharing")
    }
}

/// PUBLISH. Without an account it goes to Tones to sign in, as the web UI does.
fn open_publish(s: &mut AppState) {
    s.close_all_popovers();
    crate::ui::tones::open_publish_modal(s);

    if s.ts_auth_modal_open {
        s.page = crate::model::Page::Tones;
        s.tones_tab = crate::app_state::TonesTab::Community;
    }
}

/// Formats a signed dB readout without `-0.0 dB` (values within 0.05 dB of zero render as `+0.0 dB`).
pub(super) fn fmt_signed_db(v: f64) -> String {
    let clean = if v.abs() < 0.05 { 0.0 } else { v };
    format!("{clean:+.1} dB")
}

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
    let extra_w = (if sharing { 33.0 } else { 0.0 }) + 20.0; // +20 for chevrons on New & More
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
        .child(
            skinned_button(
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
            )
            .help(tr("common.previousPreset")),
        )
        .child(preset_pill.grow(1.0).min_w(0.0))
        .child(
            skinned_button(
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
            )
            .help(tr("common.nextPreset")),
        );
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
            .help(tr("presets.chooseANewPresetConfiguration")),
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
        .child(
            skinned_button(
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
            )
            .help(tr("common.save")),
        )
        .child(
            skinned_button(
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
            )
            .help(tr("presets.loadARandomPreset")),
        );

    if sharing {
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
                    open_publish(s);
                },
            )
            .help(publish_hint(s)),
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
        .help(tr("presets.extraPresetFunctions")),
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

    #[test]
    fn fmt_signed_db_suppresses_negative_zero() {
        assert_eq!(fmt_signed_db(-0.0), "+0.0 dB");
        assert_eq!(fmt_signed_db(-0.04), "+0.0 dB");
        assert_eq!(fmt_signed_db(0.04), "+0.0 dB");
        assert_eq!(fmt_signed_db(-0.1), "-0.1 dB");
        assert_eq!(fmt_signed_db(3.25), "+3.2 dB");
    }

    #[test]
    fn stage_theme_uses_sharp_corners_unlike_dark() {
        let stage = Theme::by_name("stage");
        let dark = Theme::by_name("dark");
        assert!(stage.corner(16.0) <= 4.0);
        assert!(stage.corner(8.0) <= 3.0);
        assert_eq!(dark.corner(16.0), 16.0);
        assert_eq!(dark.corner(8.0), 8.0);
    }
}

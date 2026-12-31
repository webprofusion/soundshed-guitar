mod device_notice;
mod gate_flyout;
mod input_flyouts;
mod input_levelling_flyout;
mod output_status;
mod pickup_match_tab;
mod preset_menus;
mod preset_pill;
mod preset_row;
mod save_modal;
mod save_modal_tabs;
mod transpose_flyout;
mod unsaved_and_update;
mod wide_bar;
mod wide_bar_sections;

pub use device_notice::build_device_notice;
pub use gate_flyout::build_gate_settings_flyout_overlay;
pub use input_flyouts::{
    build_input_levelling_modal_overlay, build_input_mode_flyout_overlay, build_other_input_hint_overlay,
};
pub use input_levelling_flyout::build_input_levelling_flyout_overlay;
use output_status::output_status_shows_loudness;
pub use output_status::{build_output_status_flyout_overlay, output_status_shown_items};
pub(crate) use preset_menus::commit_save_preset_modal;
pub(crate) use preset_menus::find_folder_for_preset;
use preset_menus::*;
pub use preset_menus::{build_new_preset_menu_overlay, build_preset_extra_menu_overlay, open_save_modal};
use preset_pill::*;
pub use preset_pill::{build_controls_sheet_overlay, build_preset_pill};
use preset_row::{more_key, new_key, save_key, step_key};
pub use save_modal::build_save_preset_modal_overlay;
pub use transpose_flyout::build_transpose_flyout_overlay;
use transpose_flyout::set_transpose_semitones;
pub use unsaved_and_update::build_update_modal_overlay;
pub use wide_bar::build_wide_control_bar;
use wide_bar::{build_input_group, meter_column_width};
use wide_bar_sections::build_output_group;

use crate::app_config;
use crate::app_state::{AppState, DropdownItem, OpenForm, PendingPresetAction};
use crate::i18n::{tr, tr_args, tr_upper};
use crate::model::{LevelReading, TelemetryState};
use crate::theme::{Theme, apply_control_box, apply_key_face, argb, backdrop_layers, set_alpha, visible};
use crate::ui::fit_row::narrow_icon;
use crate::ui::widgets::{
    ButtonLook, anchored_popover_pos, control_bar_knob_editable, dressed, icon_dropdown, icon_el, icon_rect_el,
    level_meter, mini_toggle_switch, record_anchor, rotary_knob_editable, skinned_button, toggle_switch,
    with_midi_learn,
};
use crate::ui_shared;
use rune::{
    Align, Color, Cursor, El, LineCap, Link, Path, Shape, Side, Span, canvas, col, el, rich, row, spacer, text,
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

/// Publish's tooltip: what it does, or that it needs an account first.
fn publish_hint(s: &AppState) -> &'static str {
    if s.is_signed_in_to_sharing() {
        tr("presets.publishThisPresetToTone")
    } else {
        tr("presets.signInToToneSharing")
    }
}

/// Publish. Without an account it goes to Tones to sign in, as the web UI does.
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

/// The control bar as one line: the preset, New, Save, "..." and CONTROLS.
pub fn build_compact_top_bar(s: &AppState, theme: &Theme) -> El {
    let strip = s.compact_strip_width();
    // Beside the name: previous, next, New, Save, "..." and CONTROLS, with the gaps between them.
    let name_beside = |controls_w: f32| strip - 2.0 * COMPACT_PAD - 5.0 * 33.0 - 5.0 - controls_w;
    let controls_w = label_width(tr("app.controls")) + 20.0;
    // In a very narrow window the name has the first line to itself, with the buttons under it.
    let two_lines = name_beside(28.0) < COMPACT_NAME_ROOM;
    // CONTROLS is its icon where its label would leave the preset's name too little room.
    let controls_icon = !two_lines && name_beside(controls_w) < COMPACT_NAME_ROOM;
    let pill_w = if two_lines {
        strip - 2.0 * COMPACT_PAD - 2.0 * 33.0
    } else {
        name_beside(if controls_icon { 28.0 } else { controls_w })
    };
    let badge = pill_w >= COMPACT_BADGE_ROOM;

    let line = || row().w_full().gap(5.0).center_y();
    let selector = line()
        .child(step_key(s, theme, "top/prev", -1, 28.0))
        .child(build_preset_pill(s, theme, 30.0, badge).w(0.0).grow(1.0).min_w(0.0))
        .child(step_key(s, theme, "top/next", 1, 28.0));
    let actions = row()
        .gap(5.0)
        .center_y()
        .child(new_key(s, theme, "top/new", two_lines, 28.0))
        .child(save_key(s, theme, "top/save", two_lines, 28.0))
        .child(more_key(s, theme, "top/more", 28.0));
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
    .key(COMPACT_BAR_KEY)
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

const COMPACT_BAR_KEY: &str = "ctrl/strip";
/// Either side of the compact top bar.
const COMPACT_PAD: f32 = 8.0;
/// The preset's badges show in a pill this wide or wider: the name needs the room more.
const COMPACT_BADGE_ROOM: f32 = 340.0;
/// The least a pill beside a labelled CONTROLS is left with.
const COMPACT_NAME_ROOM: f32 = 240.0;
/// No less than a key's label takes, so a row said to fit does.
pub(super) fn label_width(label: &str) -> f32 {
    label.chars().map(|c| if c.is_ascii() { 7.2 } else { 11.0 }).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn only_play_has_the_whole_bar_and_its_controls_are_a_press_away_elsewhere() {
        use crate::model::Page;

        for (page, strip) in [
            (Page::Chain, false),
            (Page::Setlist, false),
            (Page::Tones, true),
            (Page::Jam, true),
            (Page::Settings, true),
        ] {
            let mut s = AppState::for_ui_tests();
            s.viewport = [1280.0, 820.0];
            s.page = page;
            // Play has the knobs in the bar, so a sheet left open is not drawn over it.
            s.controls_sheet_open = true;
            let mut rt = rune::Runtime::new(s, crate::ui::shell::view, (1280.0, 820.0), rune::Env::new(true, 1.0));
            rt.frame(0.0);
            rt.frame(0.1);
            assert_eq!(rt.find("top/controls").is_some(), strip, "{page:?}");
            assert_eq!(rt.find("controls-sheet/card").is_some(), strip, "{page:?}");
        }
    }

    fn sheet_at(w: f32, h: f32, theme: &str) -> rune::Runtime<AppState> {
        let mut s = AppState::for_ui_tests();
        s.viewport = [w, h];
        s.client.theme = theme.to_string();
        s.page = crate::model::Page::Tones;
        s.controls_sheet_open = true;
        let mut rt = rune::Runtime::new(s, crate::ui::shell::view, (w, h), rune::Env::new(true, 1.0));

        for i in 0..4 {
            rt.frame(f64::from(i) * 0.1);
        }

        rt
    }

    #[test]
    fn the_sheet_keeps_each_group_of_the_bar_on_one_line() {
        for theme in ["dark", "stage", "studio-1973", "studio-2003"] {
            for (w, h) in [(1280.0, 820.0), (740.0, 420.0), (390.0, 780.0)] {
                let rt = sheet_at(w, h, theme);
                let shown = rt.elements();
                let at = |key: &str| {
                    let found = shown.iter().find(|e| e.key.as_deref() == Some(key));
                    found.unwrap_or_else(|| panic!("{key} at {w}, {theme}")).rect
                };
                let card = at("controls-sheet/card");

                // From the first control of a group to its last.
                for group in [
                    ["ctrl/in-meter", "ctrl/in-gain", "ctrl/gate-thresh", "ctrl/transpose"],
                    ["ctrl/eq-edit", "ctrl/doubler-delay", "ctrl/out-gain", "ctrl/out-meter"],
                ] {
                    for pair in group.windows(2) {
                        let (a, b) = (at(pair[0]), at(pair[1]));
                        assert!(b[0] >= a[0] + a[2] - 0.5, "{pair:?} at {w}, {theme}: {a:?} {b:?}");
                        assert!(b[1] < a[1] + a[3] && a[1] < b[1] + b[3], "{pair:?} at {w}, {theme}");
                    }

                    let (first, last) = (at(group[0]), at(group[3]));
                    assert!(
                        first[0] >= card[0] && last[0] + last[2] <= card[0] + card[2] + 0.5,
                        "{w}, {theme}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_flyout_opened_from_the_sheet_leaves_it_open() {
        for key in [
            "ctrl/in-cal-btn",
            "ctrl/in-mode",
            "ctrl/gate-more",
            "ctrl/transpose-more",
            "ctrl/out-status",
            "ctrl/eq-edit",
        ] {
            let mut rt = sheet_at(1280.0, 820.0, "dark");
            rt.click(key);
            rt.frame(0.5);
            let s = &rt.state;
            assert!(
                s.input_levelling_flyout_open
                    || s.input_mode_flyout_open
                    || s.gate_settings_flyout_open
                    || s.transpose_flyout_open
                    || s.output_status_flyout_open
                    || s.global_eq_open,
                "{key}"
            );
            assert!(s.controls_sheet_open, "{key}");
        }
    }
}

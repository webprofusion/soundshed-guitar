mod backing_tracks;
mod fields;
mod practice_loops;
mod practice_project_bar;
mod practice_stems;
mod practice_tabs;
mod practice_tool;
mod practice_transport;
mod practice_wave;
mod riff_capture;
mod riff_editor;
mod riff_library;
mod riff_row;
mod riff_tags_popover;
mod riff_take;
mod riff_wave;
mod scale_guide;
mod scale_guide_custom_prog;
mod scale_guide_fretboard;
mod scale_guide_summary;
mod wave_draw;
mod youtube_overlay;

pub(crate) use backing_tracks::toggle_backing_favorite;
use backing_tracks::*;
use practice_project_bar::practice_project_bar;
use practice_tool::*;
pub use practice_transport::build_practice_mix_overlay;
pub use riff_capture::{build_riff_capture_modal_overlay, save_new_riff};
use riff_library::*;
use scale_guide::*;
pub use scale_guide_fretboard::build_scale_setup_overlay;
use scale_guide_fretboard::*;
pub use youtube_overlay::build_youtube_player_overlay;

use crate::app_config;
use crate::app_state::{AppState, ConfirmAction, DropdownItem};
use crate::i18n::{tr, tr_args, tr_text, tr_upper};
use crate::model_ext::{PracticeLoopItem, ScaleGuideDot};
use crate::theme::{Theme, argb, set_alpha};
use crate::ui::fit_row::{fit_row, narrow_icon};
use crate::ui::side_menu::{tab_strip, with_menu};
use crate::ui::widgets::{
    ButtonLook, dropdown, fill_circle, h_slider, icon_el, segmented, skinned_button, tag_pill_input, toggle_switch,
};
use crate::ui_shared;
use rune::{
    Align, Color, Cursor, Drag, El, LineCap, Phase, ScrollSpec, Shape, SurfaceFit, Tx, canvas, canvas_with, col, el,
    row, spacer, text, text_input,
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
            .font(theme.ui_font(11.0, 400.0))
            .color(theme.text_secondary())
            .wrap()
            .w_full()
            .mt(12.0)
            .px(8.0)
            .py(10.0)
            .radius(8.0)
            .fill(theme.card())
            .border(1.0, theme.border())
    }));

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

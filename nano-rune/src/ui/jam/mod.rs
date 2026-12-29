mod backing_tracks;
mod fields;
mod phone;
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
mod riff_take;
mod riff_wave;
mod scale_guide;
mod scale_guide_controls;
mod scale_guide_custom_prog;
mod scale_guide_fretboard;
mod scale_guide_summary;
mod wave_draw;
mod youtube_overlay;

pub(crate) use backing_tracks::toggle_backing_favorite;
use backing_tracks::*;
use practice_project_bar::practice_project_bar;
pub(crate) use practice_project_bar::project_panel;
use practice_tool::*;
pub use practice_transport::build_practice_mix_overlay;
pub use riff_capture::{build_riff_capture_modal_overlay, save_new_riff, save_riff_window};
pub(crate) use riff_library::riff_filter_panel;
use riff_library::*;
pub use riff_take::riff_fields;
use scale_guide::*;
pub(crate) use scale_guide_controls::neck_panel;
use scale_guide_controls::*;
pub use scale_guide_custom_prog::save_custom_progression;
pub use scale_guide_fretboard::build_scale_setup_overlay;
use scale_guide_fretboard::*;
pub use youtube_overlay::build_youtube_player_overlay;

use crate::app_config;
use crate::app_state::{AppState, ConfirmAction, DropdownItem, JamSection, OpenForm};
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
    Align, Color, Cursor, Drag, El, LineCap, Phase, Shape, SurfaceFit, Tx, canvas, canvas_with, col, el, row, spacer,
    text, text_input,
};
use serde_json::json;

fn fmt_mm_ss(sec: f64) -> String {
    let total = sec.max(0.0).floor() as u64;
    format!("{}:{:02}", total / 60, total % 60)
}

const CHROMATIC: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

fn show_section(s: &mut AppState, sec: JamSection) {
    s.jam_section = sec;

    if sec == JamSection::ScaleGuide {
        s.proto.scale_guide_view_if_changed(&s.client.ext.scale_guide);
    } else if sec == JamSection::RiffLibrary {
        s.proto.get_riff_library();
    }
}

/// The Jam view (`jam-panel.html`): Backing Tracks, Scales, Riff Library, Practice Tool.
pub fn build_jam_page(s: &AppState, theme: &Theme) -> El {
    // The WebView's Jam rail (`.jam-section-btn`): a flat list, the open entry ringed, then a hint.
    let above = !s.is_wide();
    let jam = s.client.ext.feature_enabled("jamPage");
    let riffs = s.client.ext.feature_enabled("recording");
    let eff_sec = open_section(s.jam_section, jam, riffs);

    // There, each section has its own bar with a menu of these.
    if s.is_phone() {
        return col()
            .w_full()
            .h_full()
            .min_h(0.0)
            .child(build_section(s, theme, eff_sec));
    }

    let nav = |sec: JamSection, label: &'static str| {
        let active = eff_sec == sec;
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
            .on_press(move |s: &mut AppState| show_section(s, sec));

        if above { tab } else { tab.w_full() }
    };

    let mut tabs = Vec::new();

    if jam {
        tabs.push(nav(JamSection::BackingTracks, tr("jam.backingTracks")));
        tabs.push(nav(JamSection::ScaleGuide, tr("common.scales")));
    }

    if riffs {
        tabs.push(nav(JamSection::RiffLibrary, tr("jam.riffLibrary")));
    }

    if jam {
        tabs.push(nav(JamSection::PracticeTool, tr("common.practiceTool")));
    }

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
    // About the YouTube player, so with the backing tracks only (`.jam-sidebar-hint`).
    let hinted = !above && eff_sec == JamSection::BackingTracks;
    sidebar = sidebar.children(hinted.then(|| {
        text(tr("jam.findABackingTrackPin"))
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

    let main_view = build_section(s, theme, eff_sec);

    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(with_menu(theme, above, sidebar, main_view))
}

fn build_section(s: &AppState, theme: &Theme, section: JamSection) -> El {
    match section {
        JamSection::BackingTracks => build_backing_tracks_section(s, theme),
        JamSection::ScaleGuide => build_scale_guide_section(s, theme),
        JamSection::RiffLibrary => build_riff_library_section(s, theme),
        JamSection::PracticeTool => build_practice_tool_section(s, theme),
    }
}

/// The section asked for, or the first there is with its feature off: `riffs` for the Riff Library,
/// `jam` for the others. The page only shows with one of them on.
fn open_section(asked: JamSection, jam: bool, riffs: bool) -> JamSection {
    match asked {
        JamSection::RiffLibrary if riffs || !jam => asked,
        JamSection::RiffLibrary => JamSection::BackingTracks,
        _ if jam || !riffs => asked,
        _ => JamSection::RiffLibrary,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_section_switched_off_gives_way_to_one_there_is() {
        use JamSection::*;

        for asked in [BackingTracks, ScaleGuide, PracticeTool, RiffLibrary] {
            assert_eq!(open_section(asked, true, true), asked);
            assert_eq!(open_section(asked, false, true), RiffLibrary);
        }

        assert_eq!(open_section(PracticeTool, true, false), PracticeTool);
        assert_eq!(open_section(RiffLibrary, true, false), BackingTracks);
    }

    #[test]
    fn the_page_shows_while_jam_or_recording_is_on() {
        let shown = |jam: bool, recording: bool| {
            let mut s = AppState::for_tests();
            let settings = &mut s.client.ext.app_settings;
            settings.insert("features.jamPage.enabled".into(), serde_json::json!(jam));
            settings.insert("features.recording.enabled".into(), serde_json::json!(recording));
            s.client.ext.is_jam_experience_enabled()
        };
        assert!(shown(true, false) && shown(false, true) && shown(true, true));
        assert!(!shown(false, false));
    }
}

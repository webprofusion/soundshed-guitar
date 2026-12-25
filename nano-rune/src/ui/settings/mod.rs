mod audio_device;
mod audio_midi;
mod collections;
mod collections_layouts;
mod dsp_node_table;
mod dsp_perf;
mod dsp_perf_diagnostics;
mod dsp_perf_settings;
mod dsp_perf_signal;
mod general;
mod help;
mod user_interface;

use audio_midi::*;
use collections::*;
use dsp_perf::*;
use general::*;
use help::*;
use user_interface::*;

use crate::app_config;
use crate::app_state::{AppState, DropdownItem};
use crate::i18n::{tr, tr_args, tr_text, tr_upper};
use crate::model::{DensityMode, Page};
use crate::theme::{Theme, set_alpha};
use crate::ui::fit_row::{fit_row, narrow_icon};
use crate::ui::side_menu::tab_strip;
use crate::ui::widgets::{ButtonLook, dropdown, h_slider, pill_tab, skinned_button, toggle_switch};
use crate::ui_shared;
use rune::{
    Color, Cursor, El, LineCap, Path, ScrollSpec, Shape, SurfaceFit, canvas, col, el, row, spacer, text, text_input,
};
use serde_json::json;

/// Complete 6-tab WebView Settings Panel (`settings-panel.html`):
/// 0 = General, 1 = Audio & MIDI, 2 = DSP Performance, 3 = User Interface, 4 = Collections, 5 = Help.
pub fn build_settings_page(s: &AppState, theme: &Theme) -> El {
    use crate::app_state::SettingsTab;
    // The WebView's left rail (`.equipment-tab-btn`): full-width rows, the open one ringed.
    let above = !s.is_wide();
    let narrow = s.is_narrow();
    let tab = |t: SettingsTab, label: &'static str| {
        let active = s.settings_tab == t;
        let tab = row()
            .key(format!("set/tab/{}", t.as_usize()))
            .role("tab")
            .focusable(true)
            .h(36.0)
            .px(12.0)
            .center_y()
            .radius(8.0)
            .fill(if active { theme.tab_bg() } else { Color::TRANSPARENT })
            .border(
                if active { 2.0 } else { 1.0 },
                if active { theme.accent() } else { Color::TRANSPARENT },
            )
            .hover_fill(theme.tab_bg())
            .cursor(Cursor::Pointer)
            .child(text(label).font(theme.ui_font(12.5, 600.0)).color(theme.text()))
            .on_press(move |s: &mut AppState| {
                let prev = s.settings_tab;
                s.settings_tab = t;

                if t == SettingsTab::AudioMidi && s.client.ext.environment.audio_device_settings {
                    s.proto.audio_device_action("getState", json!({}));
                    s.proto.audio_device_action("watchLevels", json!({ "enabled": true }));
                } else if prev == SettingsTab::AudioMidi
                    && t != SettingsTab::AudioMidi
                    && s.client.ext.environment.audio_device_settings
                {
                    s.proto.audio_device_action("watchLevels", json!({ "enabled": false }));
                }

                if t == SettingsTab::Collections {
                    // What is in use shows on the rows; only Check Usage says it in a toast too.
                    s.client.ext.collection_usage_quiet = true;
                    s.proto.get_collection_usage();
                }
            });

        if above { tab } else { tab.w_full() }
    };

    let show_col_tab = s.client.ext.are_advanced_library_features_enabled();
    let eff_tab = if s.settings_tab == SettingsTab::Collections && !show_col_tab {
        SettingsTab::General
    } else {
        s.settings_tab
    };

    let body = match eff_tab {
        SettingsTab::General => build_general_tab(s, theme),
        SettingsTab::AudioMidi => build_audio_midi_tab(s, theme),
        SettingsTab::DspPerf => build_dsp_performance_tab(s, theme),
        SettingsTab::Ui => build_ui_tab(s, theme),
        SettingsTab::Collections => build_collections_tab(s, theme),
        SettingsTab::Help => build_help_tab(s, theme),
    };

    // What people open Settings for in the app of its own; a DAW has the audio settings.
    let (first, second) = if s.client.ext.environment.audio_device_settings {
        (SettingsTab::AudioMidi, SettingsTab::General)
    } else {
        (SettingsTab::General, SettingsTab::AudioMidi)
    };
    let tab_name = |t| match t {
        SettingsTab::AudioMidi => tr("settings.audioMidi"),
        _ => tr("common.general"),
    };
    let mut tabs = vec![
        tab(first, tab_name(first)),
        tab(second, tab_name(second)),
        tab(SettingsTab::DspPerf, tr("settings.dspPerformance")),
        tab(SettingsTab::Ui, tr("settings.userInterface")),
    ];

    if show_col_tab {
        tabs.push(tab(SettingsTab::Collections, tr("settings.collections")));
    }

    tabs.push(tab(SettingsTab::Help, tr("settings.help")));

    let update_banner = if !s.client.ext.app_info.update_available_version.is_empty() {
        let ver = s.client.ext.app_info.update_available_version.clone();
        let url = s.client.ext.app_info.update_url.clone();
        row()
            .w_full()
            .max_w(1080.0)
            .px(14.0)
            .py(10.0)
            .gap(10.0)
            .center_y()
            .radius(8.0)
            .fill(theme.accent_tint())
            .border(1.0, theme.accent())
            .child(
                text(tr_args("settings.soundshedGuitarVIsAvailable", &[("ver", &ver)]))
                    .font(theme.ui_font(12.0, 600.0))
                    .color(theme.accent()),
            )
            .child(spacer())
            .child(skinned_button(
                "set/upd-notes",
                theme,
                &s.assets,
                ButtonLook::Edged,
                None,
                Some(tr("settings.releaseNotes")),
                None,
                24.0,
                10.0,
                false,
                |s| {
                    s.update_modal_open = true;
                },
            ))
            .child(skinned_button(
                "set/upd-dl",
                theme,
                &s.assets,
                ButtonLook::Primary,
                Some("ui-share"),
                Some(tr("common.download")),
                None,
                24.0,
                10.0,
                url.is_empty(),
                move |s| {
                    s.proto.open_url(&url);
                },
            ))
    } else {
        el()
    };

    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .px(if narrow { 10.0 } else { 24.0 })
        .pt(if above { 8.0 } else { 18.0 })
        .pb(12.0)
        .gap(if above { 8.0 } else { 14.0 })
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    text(tr("common.settings"))
                        .font(theme.title_font(19.0))
                        .color(theme.text()),
                )
                .child(spacer())
                .child(skinned_button(
                    "set/close",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-close"),
                    Some(tr("common.close")),
                    None,
                    28.0,
                    11.5,
                    false,
                    |s| {
                        if s.settings_tab == SettingsTab::AudioMidi && s.client.ext.environment.audio_device_settings {
                            s.proto.audio_device_action("watchLevels", json!({ "enabled": false }));
                        }

                        s.page = s.page_before_settings;
                    },
                )),
        )
        .child(update_banner)
        .children(above.then(|| {
            tab_strip(
                "set/tabs",
                format!("set/tab/{}", eff_tab.as_usize()),
                std::mem::take(&mut tabs),
            )
        }))
        .child(
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(14.0)
                .children((!above).then(|| col().h_full().child(col().w(220.0).gap(4.0).children(tabs))))
                .child(
                    col()
                        .key(format!("set/scroll/{}", eff_tab.as_usize()))
                        .grow(1.0)
                        .min_w(0.0)
                        .h_full()
                        .min_h(0.0)
                        .scroll(ScrollSpec::default())
                        .child(body),
                ),
        )
}

fn section_card(title: &str, theme: &Theme, inner: El) -> El {
    col()
        .w_full()
        .max_w(1080.0)
        .padding(14.0)
        .gap(10.0)
        .radius(10.0)
        .fill(theme.card())
        .border(1.0, theme.border())
        .child(
            text(title)
                .font(theme.ui_font(12.5, 700.0).tracking(0.6))
                .color(theme.text()),
        )
        .child(inner)
}

/// A heading over the cards of one subject (`.equipment-tab-panel > h2`).
fn tab_heading(title: &str, theme: &Theme) -> El {
    text(title).font(theme.title_font(16.0)).color(theme.text())
}

/// How wide the names of the settings are.
const LABEL_W: f32 = 130.0;

fn setting_label(label: &str, theme: &Theme) -> El {
    text(label.to_uppercase())
        .font(theme.ui_font(10.5, 600.0).tracking(0.5))
        .color(theme.text_secondary())
        .wrap()
}

/// A setting's name in a column of its own with its control beside it (`.settings-row`).
fn setting_row(label: &str, theme: &Theme, control: El) -> El {
    row()
        .w_full()
        .center_y()
        .gap(10.0)
        .child(setting_label(label, theme).w(LABEL_W).min_w(LABEL_W))
        .child(row().w(0.0).grow(1.0).min_w(0.0).center_y().child(control))
}

/// What a setting does, under its row; none for no text.
fn setting_hint(hint: &str, theme: &Theme) -> Option<El> {
    (!hint.is_empty()).then(|| {
        text(hint)
            .font(theme.ui_font(10.5, 400.0))
            .color(theme.text_muted())
            .w_full()
            .wrap()
            .pb(6.0)
    })
}

fn setting_toggle_row<F>(key: &str, label: &str, hint: &str, checked: bool, theme: &Theme, on_toggle: F) -> El
where
    F: Fn(&mut AppState) + 'static,
{
    col()
        .w_full()
        .gap(6.0)
        .child(setting_row(
            label,
            theme,
            toggle_switch(key, theme, checked, true, on_toggle),
        ))
        .children(setting_hint(hint, theme))
}

// ── Tab 0: General ─────────────────────────────────────────────────────────────

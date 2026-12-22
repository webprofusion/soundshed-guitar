mod audio_midi;
mod collections;
mod collections_layouts;
mod dsp_perf;
mod dsp_perf_diagnostics;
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
use crate::ui::fit_row::{fit_row, icon_or_narrow, narrow_icon};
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

    let mut tabs = vec![
        tab(SettingsTab::General, tr("common.general")),
        tab(SettingsTab::AudioMidi, tr("settings.audioMidi")),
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
                .children((!above).then(|| col().h_full().pt(26.0).child(col().w(220.0).gap(4.0).children(tabs))))
                .child(
                    col()
                        .key(format!("set/scroll/{}", eff_tab.as_usize()))
                        .grow(1.0)
                        .min_w(0.0)
                        .h_full()
                        .min_h(0.0)
                        .pt(if above { 0.0 } else { 20.0 })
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
                .font(theme.ui_font(10.5, 700.0).tracking(0.8))
                .color(theme.text_muted()),
        )
        .child(inner)
}

fn setting_toggle_row<F>(key: &str, label: &str, hint: &str, checked: bool, theme: &Theme, on_toggle: F) -> El
where
    F: Fn(&mut AppState) + 'static,
{
    row()
        .w_full()
        .center_y()
        .gap(12.0)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(text(label).font(theme.ui_font(12.0, 600.0)).color(theme.text()))
                .child(
                    text(hint)
                        .font(theme.ui_font(10.0, 400.0))
                        .color(theme.text_muted())
                        .wrap()
                        .w_full(),
                ),
        )
        .child(toggle_switch(key, theme, checked, true, on_toggle))
}

// ── Tab 0: General ─────────────────────────────────────────────────────────────

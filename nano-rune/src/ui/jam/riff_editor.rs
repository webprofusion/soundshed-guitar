//! Edit Riff (`riff-save-modal.html`): the riff's details, its take's timing, and Advanced with the
//! start and end bounds, their preview and the WAV exports.

use super::fields::*;
use super::riff_capture::*;
use super::riff_take::*;
use super::*;
use crate::model_ext::RiffCaptureState;

pub(super) fn edit_riff_overlay(s: &AppState, theme: &Theme) -> El {
    let c = &s.client.ext.riffs.capture;
    let w = s.fit_w(640.0);
    let has_take = !c.editing_take_id.is_empty();
    let mut card = window_card(s, theme, w)
        .child(window_header(s, theme, "rcap/close", tr("common.editRiff"), None))
        .child(form_row(theme, tr("common.title"), title_field(s, theme)))
        .child(form_row(
            theme,
            tr("common.categories"),
            pill_field(s, theme, true, true),
        ))
        .child(form_row(theme, tr("common.tags"), pill_field(s, theme, false, true)))
        .child(form_row(theme, tr("common.notes"), notes_field(s, theme)))
        .child(form_row(theme, tr("common.used"), used_field(s, theme)));

    if has_take {
        card = card
            .child(form_row(theme, tr("common.preset"), preset_row(s, theme, w)))
            .child(form_row(theme, tr("riffs.timing"), timing_row(s, theme, c)))
            .child(advanced(s, theme, c, w - 36.0));
    }

    riff_window(card.child(footer(s, theme, tr("riffs.saveChanges"), false, save_edited_riff)))
        // A marker dragged past the window's edge must not close it, so only without Advanced.
        .on_press(|s: &mut AppState| {
            if !s.jam_riff_edit_adv_open {
                close_riff_window(s);
            }
        })
}

fn save_edited_riff(s: &mut AppState) {
    let form = riff_form(s);

    if form.title.is_empty() {
        s.client.set_toast(tr("riffs.riffTitleIsRequired"));
        return;
    }

    s.proto
        .send("updateRiff", update_payload(&s.client.ext.riffs.capture, &form));
    close_riff_window(s);
}

fn used_field(s: &AppState, theme: &Theme) -> El {
    row()
        .gap(10.0)
        .center_y()
        .child(
            toggle_switch("rcap/used-t", theme, s.jam_riff_edit_used, false, |s| {
                s.jam_riff_edit_used = !s.jam_riff_edit_used;
            })
            .label(tr("common.used")),
        )
        .child(text_box(
            "rcap/song",
            theme,
            &s.jam_riff_edit_song,
            tr("jam.songTitle"),
            tr("riffs.songOrProjectTitleOptional"),
            !s.jam_riff_edit_used,
            |s| &mut s.jam_riff_edit_song,
        ))
}

fn preset_row(s: &AppState, theme: &Theme, w: f32) -> El {
    let active = &s.client.active_preset_id;
    let load = s.jam_riff_edit_preset_id.clone();
    row()
        .gap(8.0)
        .center_y()
        .flex_wrap()
        .child(preset_field(s, theme, Some((w - 330.0).clamp(150.0, 300.0))))
        .child(
            skinned_button(
                "rcap/use-active",
                theme,
                &s.assets,
                ButtonLook::Edged,
                None,
                Some(tr("common.useActive")),
                None,
                28.0,
                11.0,
                active.is_empty() || *active == s.jam_riff_edit_preset_id,
                |s| s.jam_riff_edit_preset_id = s.client.active_preset_id.clone(),
            )
            .help(tr("riffs.storeTheCurrentlyLoadedPreset")),
        )
        .child(skinned_button(
            "rcap/load-preset",
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(tr("common.load")),
            None,
            28.0,
            11.0,
            load.is_empty() || load == *active || !s.client.preset_list.iter().any(|p| p.id == load),
            move |s| s.request_preset_action(crate::app_state::PendingPresetAction::LoadPreset(load.clone())),
        ))
}

fn timing_row(s: &AppState, theme: &Theme, c: &RiffCaptureState) -> El {
    row()
        .gap(8.0)
        .center_y()
        .flex_wrap()
        .child(tempo_box(s, theme))
        .child(unit(theme, "BPM"))
        .child(meter_boxes(s, theme))
        .child(
            labelled_switch("rcap/click-chk", theme, c.click_enabled, tr("common.click"), |s| {
                let c = &mut s.client.ext.riffs.capture;
                c.click_enabled = !c.click_enabled;
                let mut metro = json!({
                    "enabled": c.click_enabled,
                    "bpm": c.tempo_bpm,
                    "timeSigNum": c.time_sig_num,
                    "timeSigDen": c.time_sig_den,
                });

                if !c.beat_pattern.is_empty() {
                    metro["beatPattern"] = json!(c.beat_pattern);
                }

                s.proto.send("setMetronome", metro);
                s.send_riff_preview_region(true);
            })
            .help(tr("riffs.switchMetronomeClickOnOr")),
        )
        .child(
            skinned_button(
                "rcap/open-metro",
                theme,
                &s.assets,
                ButtonLook::Edged,
                None,
                Some(tr("riffs.metronome")),
                None,
                26.0,
                11.0,
                false,
                AppState::open_metronome_for_riff,
            )
            .help(tr("riffs.openMetronomeToFineTune")),
        )
}

fn section_label(theme: &Theme, key: &str) -> El {
    text(tr(key)).font(theme.ui_font(11.5, 700.0)).color(theme.modal_text())
}

fn advanced(s: &AppState, theme: &Theme, c: &RiffCaptureState, w: f32) -> El {
    let open = s.jam_riff_edit_adv_open;
    let section = col()
        .w_full()
        .radius(8.0)
        .fill(theme.modal_bg_raised())
        .border(1.0, theme.modal_border())
        .child(
            row()
                .key("rcap/edit-adv-hdr")
                .role("button")
                .focusable(true)
                .w_full()
                .h(34.0)
                .px(12.0)
                .gap(8.0)
                .center_y()
                .cursor(Cursor::Pointer)
                .on_press(|s: &mut AppState| s.jam_riff_edit_adv_open = !s.jam_riff_edit_adv_open)
                .child(icon_el(
                    &s.assets,
                    if open { "ui-chevron-down" } else { "ui-chevron-right" },
                    10.0,
                    theme.modal_text_secondary(),
                ))
                .child(section_label(theme, "common.advanced"))
                .child(unit(theme, tr("riffs.startEndTrimExportDi")).truncate()),
        );

    if !open {
        return section;
    }

    section.child(
        col()
            .w_full()
            .px(12.0)
            .pb(12.0)
            .gap(10.0)
            .child(trim_header(theme, c))
            .child(riff_wave::riff_waveform(
                s,
                theme,
                "rcap/edit-wave",
                w - 26.0,
                120.0,
                if c.take_id.is_empty() {
                    tr("riffs.loadingWaveform")
                } else {
                    tr("riffs.waveformUnavailable")
                },
            ))
            .child(transport(s, theme, c))
            .child(export_box(s, theme, c)),
    )
}

fn trim_header(theme: &Theme, c: &RiffCaptureState) -> El {
    let value = |label: &str, ratio: f64| {
        row().gap(4.0).center_y().child(unit(theme, label)).child(
            text(format!("{:.2}s", ratio * c.full_duration_sec))
                .font(theme.ui_font(12.0, 700.0))
                .color(theme.modal_text()),
        )
    };
    row()
        .w_full()
        .gap(12.0)
        .center_y()
        .flex_wrap()
        .child(section_label(theme, "riffs.startEndBounds"))
        .child(spacer())
        .child(value(tr("common.start"), c.start_ratio))
        .child(value(tr("common.end"), c.end_ratio))
        .child(unit(
            theme,
            &format!("{:.2}s · {}", c.trim_sec(), riff_bars_label(c.trim_bars())),
        ))
}

fn preview_edited(s: &mut AppState) {
    let c = &s.client.ext.riffs.capture;

    if c.preview_at.is_some() {
        s.proto.stop_demo_audio();
        s.client.ext.riffs.capture.preview_at = None;
        return;
    }

    let use_preset = s.client.ext.riffs.use_preset_on_playback;
    let mut p = json!({
        "takeId": c.editing_take_id,
        "enableGuidance": c.click_enabled,
        "startRatio": c.start_ratio,
        "endRatio": c.end_ratio,
        "repeat": s.jam_riff_repeat,
        "tempoBpm": c.tempo_bpm,
        "timeSigNum": c.time_sig_num,
        "timeSigDen": c.time_sig_den,
        "metronomeClickEnabled": c.click_enabled,
        "useRiffPreset": use_preset,
    });

    if !c.beat_pattern.is_empty() {
        p["beatPattern"] = json!(c.beat_pattern);
    }

    if use_preset && !s.jam_riff_edit_preset_id.is_empty() {
        p["presetId"] = json!(s.jam_riff_edit_preset_id);
    }

    s.proto.send("previewRiffTake", p);
}

fn transport(s: &AppState, theme: &Theme, c: &RiffCaptureState) -> El {
    let previewing = c.preview_at.is_some();
    row()
        .w_full()
        .gap(10.0)
        .center_y()
        .flex_wrap()
        .child(
            skinned_button(
                "rcap/prev",
                theme,
                &s.assets,
                if previewing {
                    ButtonLook::Active
                } else {
                    ButtonLook::Edged
                },
                Some(if previewing { "ui-stop" } else { "ui-play" }),
                None,
                Some(36.0),
                28.0,
                13.0,
                false,
                preview_edited,
            )
            .help(if previewing {
                tr("common.stopPreview")
            } else {
                tr("riffs.previewTrimmedRange")
            }),
        )
        .child(labelled_switch(
            "rcap/rep",
            theme,
            s.jam_riff_repeat,
            tr("common.repeat"),
            toggle_repeat,
        ))
        .child(skinned_button(
            "rcap/edit-rst-bounds",
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(tr("riffs.resetBounds")),
            None,
            26.0,
            11.0,
            !c.is_trimmed(),
            |s| {
                s.client.ext.riffs.capture.set_trim(0.0, 1.0);
                s.send_riff_preview_region(false);
            },
        ))
        .child(
            unit(theme, tr("riffs.nonDestructiveFullRecordingStays"))
                .w(0.0)
                .grow(1.0)
                .min_w(180.0)
                .wrap(),
        )
}

fn export_box(s: &AppState, theme: &Theme, c: &RiffCaptureState) -> El {
    let rates = ui_shared::RENDER_SAMPLE_RATES;
    let rate = s.jam_riff_export_rate;
    let cur = rates.iter().find(|r| r.value == rate).unwrap_or(&rates[0]);
    let preset = s
        .client
        .active_preset
        .as_ref()
        .map(|p| p.name.trim().to_string())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| tr("riffs.currentSignalChain").to_string());
    let export = |key: &str, label: &'static str, mode: &'static str, look: ButtonLook| {
        let take = c.editing_take_id.clone();
        skinned_button(
            key,
            theme,
            &s.assets,
            look,
            None,
            Some(tr(label)),
            None,
            28.0,
            11.0,
            false,
            move |s| {
                let c = &s.client.ext.riffs.capture;
                let bounds = Some((c.start_ratio, c.end_ratio));
                s.proto.send(
                    "exportRiffTake",
                    export_payload(&take, mode, bounds, s.jam_riff_export_rate),
                );
            },
        )
    };
    col()
        .w_full()
        .gap(8.0)
        .padding(10.0)
        .radius(6.0)
        .border(1.0, theme.modal_border())
        .child(
            row()
                .w_full()
                .gap(10.0)
                .center_y()
                .flex_wrap()
                .child(section_label(theme, "riffs.exportWav16Bit"))
                .child(unit(
                    theme,
                    &tr_args("riffs.renderedUsesActivePreset", &[("presetName", &preset)]),
                )),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .flex_wrap()
                .child(export("rcap/exp-di", "riffs.exportDi", "di", ButtonLook::Edged))
                .child(export(
                    "rcap/exp-ren",
                    "riffs.exportRendered",
                    "rendered",
                    ButtonLook::Primary,
                ))
                .child(unit(theme, tr("riffs.renderRate")))
                .child(
                    dropdown(
                        "rcap/exp-sr",
                        s,
                        theme,
                        tr_text(cur.label),
                        Some(150.0),
                        28.0,
                        rates
                            .iter()
                            .map(|r| DropdownItem::new(tr_text(r.label), r.value == cur.value))
                            .collect(),
                        move |s, i| s.jam_riff_export_rate = rates.get(i).map_or(0, |r| r.value),
                    )
                    .help(tr("riffs.sampleRateForRenderedWav")),
                ),
        )
}

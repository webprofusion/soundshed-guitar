use super::fields::*;
use super::riff_take::*;
use super::*;
use crate::model_ext::RiffCaptureState;
use crate::ui::scroll_bar::ScrollBar;

/// New Riff (`riff-capture-modal.html`) while no riff is being edited, else Edit Riff.
pub fn build_riff_capture_modal_overlay(s: &AppState, theme: &Theme) -> El {
    if s.client.ext.riffs.capture.editing_riff_id.is_empty() {
        new_riff_overlay(s, theme)
    } else {
        riff_editor::edit_riff_overlay(s, theme)
    }
}

/// Closes either window. A recording that runs is thrown away and a preview stops.
pub(super) fn close_riff_window(s: &mut AppState) {
    s.close_all_popovers();
}

/// A modal's title bar with its close button.
pub(super) fn window_header(s: &AppState, theme: &Theme, key: &str, title: &str, badge: Option<El>) -> El {
    row()
        .w_full()
        .center_y()
        .gap(8.0)
        .child(text(title).font(theme.title_font(15.0)).color(theme.modal_text()))
        .child(spacer())
        .children(badge)
        .child(
            skinned_button(
                key,
                theme,
                &s.assets,
                ButtonLook::Tool,
                Some("ui-close"),
                None,
                Some(26.0),
                26.0,
                13.0,
                false,
                AppState::request_close_riff,
            )
            .help(tr("common.close")),
        )
}

/// Categories, Tags or the like as pills with suggestions.
pub(super) fn pill_field(s: &AppState, theme: &Theme, categories: bool, suggest: bool) -> El {
    let sugg = if suggest {
        riff_suggestions(&s.client.ext.riffs.riffs, categories)
    } else {
        Vec::new()
    };

    fn add(list: &mut Vec<String>, typed: &mut crate::text_field::TextEdit, word: String) {
        for w in word.split(',').map(str::trim).filter(|w| !w.is_empty()) {
            if !list.iter().any(|t| t.eq_ignore_ascii_case(w)) {
                list.push(w.to_string());
            }
        }

        *typed = crate::text_field::TextEdit::new("");
    }

    if categories {
        tag_pill_input(
            "rcap/cats",
            theme,
            &s.assets,
            &s.jam_ui.riff_categories,
            &sugg,
            &s.jam_riff_edit_categories,
            if suggest {
                tr("riffs.addCategory")
            } else {
                tr("riffs.eGMetalRhythm")
            },
            |s| &mut s.jam_riff_edit_categories,
            |s, word| add(&mut s.jam_ui.riff_categories, &mut s.jam_riff_edit_categories, word),
            |s, word| s.jam_ui.riff_categories.retain(|t| *t != word),
        )
    } else {
        tag_pill_input(
            "rcap/tags",
            theme,
            &s.assets,
            &s.riff_save_tag_list,
            &sugg,
            &s.riff_save_tags,
            if suggest {
                tr("common.addTag")
            } else {
                tr("riffs.eGDropCTight")
            },
            |s| &mut s.riff_save_tags,
            |s, word| add(&mut s.riff_save_tag_list, &mut s.riff_save_tags, word),
            |s, word| s.riff_save_tag_list.retain(|t| *t != word),
        )
    }
}

/// Title, with the Favorite switch after it.
pub(super) fn title_field(s: &AppState, theme: &Theme) -> El {
    row()
        .gap(10.0)
        .center_y()
        .child(text_box(
            "rcap/title",
            theme,
            &s.jam_riff_save_title,
            tr("common.title"),
            tr("riffs.palmMutedVerseRiff"),
            false,
            |s| &mut s.jam_riff_save_title,
        ))
        .child(
            labelled_switch(
                "rcap/fav-t",
                theme,
                s.jam_riff_edit_favorite,
                tr("riffs.favorite"),
                |s| s.jam_riff_edit_favorite = !s.jam_riff_edit_favorite,
            )
            .help(tr("riffs.favouritedRiffsAlsoAppearIn")),
        )
}

pub(super) fn notes_field(s: &AppState, theme: &Theme) -> El {
    row().child(text_box(
        "rcap/notes",
        theme,
        &s.riff_save_notes,
        tr("common.notes"),
        tr("riffs.worksWithModernHighGain"),
        false,
        |s| &mut s.riff_save_notes,
    ))
}

/// The preset stored with the riff: none, one of the library's, or the saved one that is gone.
pub(super) fn preset_field(s: &AppState, theme: &Theme, w: Option<f32>) -> El {
    let chosen = s.jam_riff_edit_preset_id.clone();
    let active = &s.client.active_preset_id;
    let name_of = |id: &str, name: &str| {
        if name.trim().is_empty() {
            id.to_string()
        } else {
            name.trim().to_string()
        }
    };
    let mut presets: Vec<(String, String)> = s
        .client
        .preset_list
        .iter()
        .filter(|p| !p.id.is_empty())
        .map(|p| (p.id.clone(), name_of(&p.id, &p.name)))
        .collect();
    presets.sort_by_key(|(_, name)| name.to_lowercase());

    let mut options = vec![(String::new(), tr("riffs.noneUseActivePreset").to_string())];
    options.extend(presets.into_iter().map(|(id, name)| {
        let label = if id == *active {
            tr_args("riffs.active", &[("label", &name)])
        } else {
            name
        };
        (id, label)
    }));

    if !options.iter().any(|(id, _)| *id == chosen) {
        let saved = riff_preset_name(s, &chosen);
        let shown = name_of(&chosen, &saved);
        options.push((
            chosen.clone(),
            tr_args("riffs.saved", &[("fallbackPresetName", &shown)]),
        ));
    }

    let label = options
        .iter()
        .find(|(id, _)| *id == chosen)
        .map(|(_, l)| l.clone())
        .unwrap_or_default();
    let items = options
        .iter()
        .map(|(id, l)| DropdownItem::new(l.as_str(), *id == chosen))
        .collect();
    let ids: Vec<String> = options.into_iter().map(|(id, _)| id).collect();
    dropdown("rcap/preset-dd", s, theme, &label, w, 28.0, items, move |s, i| {
        if let Some(id) = ids.get(i) {
            s.jam_riff_edit_preset_id = id.clone();
        }
    })
    .label(tr("riffs.presetStoredWithRiff"))
}

/// Tempo, for either window.
pub(super) fn tempo_box(s: &AppState, theme: &Theme) -> El {
    let bpm = format!("{:.0}", s.client.ext.riffs.capture.tempo_bpm);
    number_box(
        "rcap/bpm-num",
        s,
        theme,
        &bpm,
        bpm.clone(),
        tr("riffs.tempoBpm"),
        58.0,
        |s, v| {
            s.client.ext.riffs.capture.tempo_bpm = v.round().clamp(30.0, 300.0);
            s.riff_timing_changed();
        },
    )
}

/// The time signature as two numbers, for either window.
pub(super) fn meter_boxes(s: &AppState, theme: &Theme) -> El {
    let c = &s.client.ext.riffs.capture;
    let (num, den) = (c.time_sig_num.to_string(), c.time_sig_den.to_string());
    row()
        .gap(6.0)
        .center_y()
        .child(number_box(
            "rcap/ts-num",
            s,
            theme,
            &num,
            num.clone(),
            tr("riffs.timeSignatureNumerator"),
            44.0,
            |s, v| {
                s.client.ext.riffs.capture.time_sig_num = (v.round() as i32).clamp(1, 16);
                s.riff_timing_changed();
            },
        ))
        .child(unit(theme, "/"))
        .child(number_box(
            "rcap/ts-den",
            s,
            theme,
            &den,
            den.clone(),
            tr("riffs.timeSignatureDenominator"),
            44.0,
            |s, v| {
                s.client.ext.riffs.capture.time_sig_den = (v.round() as i32).clamp(1, 16);
                s.riff_timing_changed();
            },
        ))
}

/// The window's backdrop with `card` centred on it.
pub(super) fn riff_window(card: El) -> El {
    el().key("riff-cap/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0xB3000000))
        .on_press(|_: &mut AppState| {})
        .child(card)
}

pub(super) fn window_card(s: &AppState, theme: &Theme, w: f32) -> El {
    col()
        .key("riff-cap/card")
        .w(w)
        .max_h(s.dialog_room())
        .scroll_with_bar(theme)
        .padding(18.0)
        .gap(10.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(14.0, 36.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
}

fn new_riff_overlay(s: &AppState, theme: &Theme) -> El {
    let c = &s.client.ext.riffs.capture;
    let w = s.fit_w(760.0);
    let live = c.active || c.armed;
    let rec = live.then(|| {
        el().px(8.0)
            .py(2.0)
            .radius(4.0)
            .fill(set_alpha(theme.error(), 0.16))
            .border(1.0, set_alpha(theme.error(), 0.6))
            .child(
                text(tr("riffs.rec"))
                    .font(theme.ui_font(11.0, 600.0))
                    .color(theme.error()),
            )
    });

    let mut card = window_card(s, theme, w)
        .child(window_header(s, theme, "rcap/close", tr("common.newRiff"), rec))
        .child(row().child(segmented(
            "rcap/tab",
            theme,
            &[tr("common.main").to_string(), tr("common.advanced").to_string()],
            Some(s.jam_riff_cap_tab.min(1)),
            26.0,
            |s, idx| s.jam_riff_cap_tab = idx,
        )));

    if live {
        card = card.border(1.0, set_alpha(theme.error(), 0.7));
    }

    card = if s.jam_riff_cap_tab == 1 {
        advanced_rows(s, theme, c, card)
    } else {
        main_rows(s, theme, card)
    };

    let trimmable = c.has_audio && !live;
    card = card
        .child(actions(s, theme, c))
        .children(trimmable.then(|| form_row(theme, tr("riffs.trimLoop"), trim_controls(s, theme, c))))
        // The waveform has something to show once a take is recording.
        .children(
            (c.has_audio || c.active).then(|| riff_wave::riff_waveform(s, theme, "rcap/wave", w - 36.0, 120.0, "")),
        )
        .children(trimmable.then(|| {
            text(tr("riffs.dragTheVerticalTrimMarkers"))
                .font(theme.ui_font(11.0, 400.0))
                .color(theme.modal_text_muted())
                .w_full()
                .wrap()
        }));

    if trimmable {
        card = card
            .child(el().w_full().h(1.0).fill(theme.modal_border()))
            .child(
                text(tr_upper("riffs.saveTake"))
                    .font(theme.ui_font(11.0, 700.0).tracking(0.8))
                    .color(theme.modal_text_secondary()),
            )
            .child(form_row(theme, tr("common.title"), title_field(s, theme)))
            .child(form_row(
                theme,
                tr("common.categories"),
                pill_field(s, theme, true, false),
            ))
            .child(form_row(theme, tr("common.tags"), pill_field(s, theme, false, false)))
            .child(form_row(theme, tr("common.notes"), notes_field(s, theme)))
            .child(form_row(
                theme,
                tr("common.preset"),
                row().child(preset_field(s, theme, Some((w - 150.0).min(320.0)))),
            ));
    }

    riff_window(card.child(footer(
        s,
        theme,
        tr("riffs.saveTake"),
        !c.has_audio || live,
        save_new_riff,
    )))
}

/// Cancel and the window's own button.
pub(super) fn footer(s: &AppState, theme: &Theme, save: &str, disabled: bool, on_save: fn(&mut AppState)) -> El {
    row()
        .w_full()
        .justify_end()
        .gap(8.0)
        .child(skinned_button(
            "rcap/cancel",
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(tr("common.cancel")),
            None,
            30.0,
            11.5,
            false,
            AppState::request_close_riff,
        ))
        .child(skinned_button(
            "rcap/save",
            theme,
            &s.assets,
            ButtonLook::Primary,
            None,
            Some(save),
            None,
            30.0,
            11.5,
            disabled,
            on_save,
        ))
}

pub fn save_new_riff(s: &mut AppState) {
    let form = riff_form(s);

    if form.title.is_empty() {
        s.client.set_toast(tr("riffs.riffTitleIsRequired"));
        return;
    }

    let c = &s.client.ext.riffs.capture;

    if !c.has_audio {
        s.client.set_toast(tr("riffs.noCapturedTakeAvailableYet"));
        return;
    }

    s.proto.send(
        "saveRiffTake",
        save_payload(c, &form, &s.riff_cap_pattern_type, &s.jam_riff_pattern_id.text),
    );
    close_riff_window(s);
}

fn main_rows(s: &AppState, theme: &Theme, card: El) -> El {
    card.child(form_row(
        theme,
        tr("common.tempo"),
        row()
            .gap(8.0)
            .center_y()
            .child(tempo_box(s, theme))
            .child(unit(theme, "BPM"))
            .child(
                skinned_button(
                    "rcap/sync-metro",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("riffs.metro")),
                    None,
                    26.0,
                    11.0,
                    false,
                    |s| {
                        let bpm = s.client.ext.metronome.bpm;

                        if bpm > 0.0 {
                            s.client.ext.riffs.capture.tempo_bpm = bpm.round().clamp(30.0, 300.0);
                        } else {
                            s.client.set_toast(tr("riffs.metronomeIsNotActive"));
                        }
                    },
                )
                .help(tr("riffs.copyCurrentMetronomeTempo")),
            ),
    ))
}

fn actions(s: &AppState, theme: &Theme, c: &RiffCaptureState) -> El {
    let live = c.active || c.armed;
    let stop = tr_args("riffs.stop", &[("stopSvg", &"■")]);
    let previewing = c.preview_at.is_some();
    row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(skinned_button(
            "rcap/rec",
            theme,
            &s.assets,
            if live { ButtonLook::Danger } else { ButtonLook::Primary },
            None,
            Some(if live { &stop } else { tr("riffs.record") }),
            None,
            30.0,
            11.5,
            false,
            |s| {
                let c = &s.client.ext.riffs.capture;

                if c.active || c.armed {
                    s.stop_riff_recording();
                } else {
                    s.arm_riff_capture();
                }
            },
        ))
        .children((c.has_audio && !live).then(|| {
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
                30.0,
                13.0,
                false,
                |s| {
                    let c = &s.client.ext.riffs.capture;

                    if c.preview_at.is_some() {
                        s.proto.stop_demo_audio();
                        s.client.ext.riffs.capture.preview_at = None;
                        return;
                    }

                    s.proto.send(
                        "previewCapturedRiff",
                        json!({
                            "startRatio": c.start_ratio,
                            "endRatio": c.end_ratio,
                            "repeat": s.jam_riff_repeat,
                        }),
                    );
                },
            )
            .help(if previewing {
                tr("common.stopPreview")
            } else {
                tr("common.preview")
            })
        }))
        .child(
            text(capture_status(s))
                .font(theme.ui_font(12.0, 400.0))
                .color(theme.modal_text_secondary())
                .w(0.0)
                .grow(1.0)
                .min_w(0.0)
                .wrap(),
        )
}

/// Switches Repeat, also for the preview that is playing.
pub(super) fn toggle_repeat(s: &mut AppState) {
    s.jam_riff_repeat = !s.jam_riff_repeat;
    s.send_riff_preview_region(false);
}

fn trim_controls(s: &AppState, theme: &Theme, c: &RiffCaptureState) -> El {
    let sec = |ratio: f64| {
        text(format!(
            "{:.2}s",
            if c.has_audio { ratio * c.full_duration_sec } else { 0.0 }
        ))
        .font(theme.ui_font(12.0, 600.0))
        .color(theme.modal_text())
    };
    row()
        .gap(8.0)
        .center_y()
        .flex_wrap()
        .child(unit(theme, tr("common.start")))
        .child(sec(c.start_ratio))
        .child(unit(theme, tr("common.end")))
        .child(sec(c.end_ratio))
        .child(labelled_switch(
            "rcap/rep",
            theme,
            s.jam_riff_repeat,
            tr("common.repeat"),
            toggle_repeat,
        ))
        .child(skinned_button(
            "rcap/trim-apply",
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(tr("riffs.cropToMarkers")),
            None,
            26.0,
            11.0,
            !c.has_audio || c.active,
            |s| {
                let c = &s.client.ext.riffs.capture;
                s.proto.send(
                    "trimCapturedRiff",
                    json!({ "startRatio": c.start_ratio, "endRatio": c.end_ratio }),
                );
            },
        ))
}

fn advanced_rows(s: &AppState, theme: &Theme, c: &RiffCaptureState, card: El) -> El {
    let mt = &s.client.ext.metronome;
    let bars = if c.has_audio {
        riff_bars_label(c.trim_bars())
    } else {
        tr("riffs.barsNone").to_string()
    };
    let count_in = c.count_in_bars.to_string();
    let vol = ((mt.volume_db + 60.0) / 66.0).clamp(0.0, 1.0);

    card.child(form_row(
        theme,
        tr("common.timeSignature"),
        row()
            .gap(10.0)
            .center_y()
            .child(meter_boxes(s, theme))
            .child(unit(theme, &bars)),
    ))
    .child(form_row(
        theme,
        tr("riffs.pattern"),
        row()
            .gap(10.0)
            .center_y()
            .child(segmented(
                "rcap/pat-seg",
                theme,
                &[tr("common.click").to_string(), tr("riffs.drumMidi").to_string()],
                Some(usize::from(s.riff_cap_pattern_type == "drum")),
                26.0,
                |s, idx| s.riff_cap_pattern_type = if idx == 1 { "drum" } else { "click" }.to_string(),
            ))
            .child(unit(theme, tr("riffs.patternId")))
            .child(text_box(
                "rcap/pattern-id",
                theme,
                &s.jam_riff_pattern_id,
                tr("riffs.patternId"),
                tr("riffs.eGRock44"),
                false,
                |s| &mut s.jam_riff_pattern_id,
            )),
    ))
    .child(form_row(
        theme,
        tr("common.countIn"),
        row()
            .gap(8.0)
            .center_y()
            .child(number_box(
                "rcap/count-in",
                s,
                theme,
                &count_in,
                count_in.clone(),
                tr("common.countIn"),
                44.0,
                |s, v| s.client.ext.riffs.capture.count_in_bars = (v.round() as i32).clamp(0, 8),
            ))
            .child(unit(theme, tr("common.bars"))),
    ))
    .child(form_row(
        theme,
        tr("common.clickVolume"),
        row()
            .gap(8.0)
            .center_y()
            .child(h_slider(
                "rcap/click-vol",
                theme,
                160.0,
                vol as f32,
                48.0 / 66.0,
                |s, n| {
                    s.client.ext.metronome.volume_db = (n as f64 * 66.0 - 60.0).round().clamp(-60.0, 6.0);
                    s.proto.send_metronome(&s.client.ext.metronome);
                },
            ))
            .child(unit(theme, &format!("{:.0} dB", mt.volume_db))),
    ))
    .child(form_row(
        theme,
        tr("riffs.metronomeClick"),
        labelled_switch(
            "rcap/click-chk",
            theme,
            c.click_enabled,
            tr("riffs.playClickDuringCountIn"),
            |s| {
                let c = &mut s.client.ext.riffs.capture;
                c.click_enabled = !c.click_enabled;
            },
        ),
    ))
    .child(form_row(theme, tr("riffs.beatPattern"), beat_dots(s, theme, c)))
}

/// The metronome's beats, each a press away from its next level.
fn beat_dots(s: &AppState, theme: &Theme, c: &RiffCaptureState) -> El {
    let mt = &s.client.ext.metronome;
    let count = mt.beat_pattern.len().max(c.time_sig_num.max(1) as usize).min(16);
    let mut dots = row().gap(8.0).center_y().flex_wrap();

    for bi in 0..count {
        let lvl = mt.beat_pattern.get(bi).map_or("normal", |x| x.as_str());

        let (d, fill) = match lvl {
            "accent" => (20.0, theme.accent()),
            "medium" => (17.0, set_alpha(theme.modal_text(), 0.72)),
            "silent" => (14.0, Color::TRANSPARENT),
            _ => (15.0, set_alpha(theme.modal_text(), 0.45)),
        };

        let edge = if lvl == "silent" {
            theme.modal_border()
        } else {
            Color::TRANSPARENT
        };
        dots = dots.child(
            el().key(format!("rcap/beat/{bi}"))
                .size(26.0, 26.0)
                .center()
                .cursor(Cursor::Pointer)
                .help(tr_args("metronome.beat", &[("index", &(bi + 1)), ("level", &lvl)]))
                .on_press(move |s: &mut AppState| {
                    let m = &mut s.client.ext.metronome;

                    if m.beat_pattern.len() <= bi {
                        m.beat_pattern.resize(bi + 1, "normal".to_string());
                    }

                    m.beat_pattern[bi] = match m.beat_pattern[bi].as_str() {
                        "accent" => "medium",
                        "medium" => "normal",
                        "normal" => "silent",
                        _ => "accent",
                    }
                    .to_string();
                    s.proto.send_metronome(m);
                })
                .child(el().size(d, d).radius(d * 0.5).fill(fill).border(1.5, edge)),
        );
    }

    dots
}

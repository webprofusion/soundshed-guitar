use super::looper::looper_layer_swatch;
use super::*;

/// The metronome's own range (MetronomeService).
const DRUMS_MIN_DB: f64 = -60.0;
const DRUMS_MAX_DB: f64 = 12.0;
const DRUMS_DEFAULT_DB: f64 = -12.0;

/// The drums, first of the loop's layers whether it has any or none: the metronome, with its start
/// and stop, level, pan and kit (the WebView's looper/drums.ts). The metronome is the state.
fn build_drums_row(s: &AppState, theme: &Theme) -> El {
    let m = &s.client.ext.metronome;
    let kit = m
        .click_types
        .iter()
        .find(|(id, _)| *id == m.click_type)
        .map_or(tr("common.metronome"), |(_, label)| label.as_str());
    let norm = |db: f64| ((db - DRUMS_MIN_DB) / (DRUMS_MAX_DB - DRUMS_MIN_DB)).clamp(0.0, 1.0) as f32;
    let caption = |label: &str| text(label).font(theme.ui_font(11.0, 600.0)).color(theme.text_muted());
    let value = |shown: String, width: f32| {
        text(shown)
            .font(theme.ui_font(11.0, 600.0))
            .color(theme.text_secondary())
            .w(width)
    };
    fit_row(s, "loop/drums", || {
        row()
            .key("loop/drums")
            .px(8.0)
            .py(5.0)
            .gap(6.0)
            .center_y()
            .radius(6.0)
            .fill(theme.card())
            .border(1.0, theme.border())
            .child(
                skinned_button(
                    "loop/drums/play",
                    theme,
                    &s.assets,
                    if m.enabled {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Soft
                    },
                    Some(if m.enabled { "ui-stop" } else { "ui-play" }),
                    None,
                    Some(26.0),
                    22.0,
                    10.0,
                    false,
                    |s| s.proto.toggle_metronome(&mut s.client),
                )
                .help(
                    tr(if m.enabled {
                        "looper.stopTheDrums"
                    } else {
                        "looper.startTheDrums"
                    })
                    .to_string(),
                ),
            )
            .child(
                text(tr("looper.drums"))
                    .font(theme.ui_font(11.0, 600.0))
                    .color(theme.text())
                    .w(96.0),
            )
            .child(
                skinned_button(
                    "loop/drums/kit",
                    theme,
                    &s.assets,
                    ButtonLook::Soft,
                    None,
                    Some(kit),
                    None,
                    24.0,
                    11.0,
                    false,
                    |s| s.metronome_modal_open = true,
                )
                .help(tr("looper.drumsSound").to_string()),
            )
            .child(spacer())
            .child(
                row()
                    .gap(4.0)
                    .center_y()
                    .child(caption(tr("common.level")))
                    .child(
                        h_slider(
                            "loop/drums/level",
                            theme,
                            90.0,
                            norm(m.volume_db),
                            norm(DRUMS_DEFAULT_DB),
                            |s, n| {
                                let db = DRUMS_MIN_DB + n as f64 * (DRUMS_MAX_DB - DRUMS_MIN_DB);
                                s.client.ext.metronome.volume_db = db.round();
                                s.proto.send_metronome(&s.client.ext.metronome);
                            },
                        )
                        .help(tr("common.level")),
                    )
                    .child(value(format!("{:.0} dB", m.volume_db), 40.0)),
            )
            .child(
                row()
                    .gap(4.0)
                    .center_y()
                    .child(caption(tr("common.pan")))
                    .child(
                        h_slider(
                            "loop/drums/pan",
                            theme,
                            52.0,
                            ((m.pan + 1.0) * 0.5) as f32,
                            0.5,
                            |s, n| {
                                s.client.ext.metronome.pan = (n as f64 * 2.0 - 1.0).clamp(-1.0, 1.0);
                                s.proto.send_metronome(&s.client.ext.metronome);
                            },
                        )
                        .help(tr("common.pan")),
                    )
                    .child(value(crate::model::format_pan(m.pan), 24.0)),
            )
    })
}

pub(super) fn build_looper_layers_panel(s: &AppState, theme: &Theme, l: &LooperState) -> El {
    let rec_col = argb(0xFFD9444C);
    let mut layers_col = col().w_full().px(12.0).py(8.0).gap(6.0).fill(theme.surface());
    let busy = l
        .layers
        .iter()
        .any(|layer| layer.recording || layer.retone_progress.is_some());
    let riff_dd = {
        let riffs = &s.client.ext.riffs.riffs;

        if riffs.is_empty() {
            el()
        } else {
            // The preferred take, else the last, as the other UIs pick it.
            let mut items: Vec<DropdownItem> = Vec::new();
            let mut take_ids: Vec<String> = Vec::new();

            for r in riffs {
                let preferred = r.takes.iter().find(|t| t.id == r.preferred_take_id);

                if let Some(take) = preferred.or_else(|| r.takes.last()) {
                    let title = if r.title.is_empty() {
                        tr("common.riff")
                    } else {
                        r.title.as_str()
                    };
                    items.push(DropdownItem::new(title, false));
                    take_ids.push(take.id.clone());
                }
            }

            dropdown(
                "loop/add-riff",
                s,
                theme,
                tr("app.addRiff"),
                Some(104.0),
                22.0,
                items,
                move |s, i| {
                    if let Some(take_id) = take_ids.get(i) {
                        s.proto.send("addRiffAsLooperLayer", json!({ "takeId": take_id }));
                    }
                },
            )
        }
    };
    layers_col = layers_col.child(
        row()
            .w_full()
            .gap(6.0)
            .center_y()
            .child(
                text(tr_upper("common.layers"))
                    .font(theme.ui_font(11.0, 700.0).tracking(0.8))
                    .color(theme.text_muted()),
            )
            .child(spacer())
            .child(riff_dd)
            .child(skinned_button(
                "loop/reamp-all",
                theme,
                &s.assets,
                ButtonLook::Edged,
                None,
                Some(tr("looper.reAmpAllWithThe")),
                None,
                24.0,
                11.0,
                l.layers.is_empty() || busy,
                |s| {
                    // No presetId: the engine then re-amps through the live rig and its active
                    // scene (PluginControllerLooper.cpp), as the WebView asks.
                    s.proto.send("retoneLooperLayer", json!({ "layerIds": "all" }));
                },
            )),
    );

    layers_col = layers_col.child(build_drums_row(s, theme));

    for (idx, layer) in l.layers.iter().enumerate() {
        let lid1 = layer.id.clone();
        let lid2 = layer.id.clone();
        let lid3 = layer.id.clone();
        let lid4 = layer.id.clone();
        let lid5 = layer.id.clone();
        let lid6 = layer.id.clone();
        let lid7 = layer.id.clone();
        let lid8 = layer.id.clone();
        let lid9 = layer.id.clone();
        let lid_ren = layer.id.clone();
        let lid_sub = layer.id.clone();
        let lid_blur = layer.id.clone();
        let title_orig = layer.title.clone();
        let muted = layer.muted;
        let solo = layer.solo;
        let level_norm = (layer.level / 2.0).clamp(0.0, 1.0) as f32;
        let bal_norm = ((layer.balance + 1.0) * 0.5).clamp(0.0, 1.0) as f32;
        let bal_lbl = crate::model::format_pan(layer.balance);
        let is_renaming = s.looper_layer_rename_id.as_deref() == Some(layer.id.as_str());
        let lcol = looper_layer_swatch(idx);

        // Per-layer mini waveform
        let mw = 68.0_f32;
        let mh = 20.0_f32;
        let mut msh = Shape::new().view_box(mw, mh);
        let mmid = mh * 0.5;
        msh = msh.line(
            [0.0, mmid],
            [mw, mmid],
            1.0,
            LineCap::Butt,
            set_alpha(theme.text(), 0.14),
        );

        if !layer.peaks.is_empty() {
            let n = layer.peaks.len().max(1);
            let wcol = if muted {
                set_alpha(theme.text_muted(), 0.35)
            } else {
                set_alpha(lcol, 0.85)
            };

            for (i, &pk) in layer.peaks.iter().enumerate() {
                let x = (i as f32 / n as f32) * mw;
                let amp = pk.clamp(0.0, 1.0) * (mh * 0.44);
                msh = msh.line([x, mmid - amp], [x, mmid + amp], 1.2, LineCap::Butt, wcol);
            }
        }

        let title_el = if is_renaming {
            row()
                .w(118.0)
                .h(22.0)
                .px(5.0)
                .center_y()
                .radius(4.0)
                .fill(theme.input())
                .border(1.0, theme.accent())
                .child(
                    text_input(&s.looper_layer_rename_edit, theme.ui_font(11.0, 600.0))
                        .single_line()
                        .label(tr("looper.layerName"))
                        .help(tr("looper.layerName"))
                        .color(theme.text())
                        .grow(1.0)
                        .min_w(0.0)
                        .autofocus()
                        .on_edit(|s: &mut AppState| &mut s.looper_layer_rename_edit)
                        .on_submit(move |s: &mut AppState, _tx| {
                            let nm = s.looper_layer_rename_edit.text.trim().to_string();

                            if !nm.is_empty() {
                                s.proto.set_looper_layer(json!({ "layerId": lid_sub, "title": nm }));
                            }

                            s.looper_layer_rename_id = None;
                        })
                        .on_focus_lost(move |s: &mut AppState, _tx| {
                            if s.looper_layer_rename_id.as_deref() == Some(lid_blur.as_str()) {
                                let nm = s.looper_layer_rename_edit.text.trim().to_string();

                                if !nm.is_empty() {
                                    s.proto.set_looper_layer(json!({ "layerId": lid_blur, "title": nm }));
                                }

                                s.looper_layer_rename_id = None;
                            }
                        })
                        .on_input_key(|s: &mut AppState, ev, _tx| {
                            if ev.key == Key::Escape {
                                s.looper_layer_rename_id = None;
                                true
                            } else {
                                false
                            }
                        }),
                )
        } else {
            row()
                .w(118.0)
                .gap(4.0)
                .center_y()
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    s.looper_layer_rename_id = Some(lid_ren.clone());
                    s.looper_layer_rename_edit = crate::text_field::TextEdit::new(&title_orig);
                })
                .child(
                    text(layer.title.as_str())
                        .font(theme.ui_font(11.0, 600.0))
                        .color(theme.text())
                        .grow(1.0)
                        .truncate(),
                )
                .child(icon_el(&s.assets, "ui-edit", 10.0, theme.text_muted()))
        };

        let lrow = fit_row(s, &format!("loop/layer/{}", layer.id), || {
            let mut lrow = row()
                .key(format!("loop/layer/{}", layer.id))
                .px(8.0)
                .py(5.0)
                .gap(6.0)
                .center_y()
                .radius(6.0)
                .fill(theme.card())
                .border(1.0, theme.border())
                .child(el().size(10.0, 20.0).radius(3.0).fill(lcol))
                .child(title_el)
                .child(if layer.recording {
                    el().px(6.0)
                        .py(2.0)
                        .radius(4.0)
                        .fill(set_alpha(rec_col, 0.2))
                        .border(1.0, rec_col)
                        .child(
                            text(tr("looper.recording"))
                                .font(theme.ui_font(11.0, 700.0))
                                .color(rec_col),
                        )
                } else {
                    el().w(mw)
                        .h(mh)
                        .radius(4.0)
                        .fill(theme.input())
                        .child(canvas(msh).size(mw, mh))
                })
                .child(skinned_button(
                    &format!("loop/reamp/{}", layer.id),
                    theme,
                    &s.assets,
                    if layer.is_reamped {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Soft
                    },
                    Some("ui-refresh"),
                    Some(if layer.preset_name.is_empty() {
                        tr("app.reAmp")
                    } else {
                        layer.preset_name.as_str()
                    }),
                    None,
                    24.0,
                    11.0,
                    layer.recording || layer.retone_progress.is_some(),
                    move |s| {
                        s.proto.send("retoneLooperLayer", json!({ "layerIds": [lid1] }));
                    },
                ));

            if let Some(progress) = layer.retone_progress {
                lrow = lrow.child(
                    text(tr_args(
                        "looper.reAmping",
                        &[("retoneProgress", &format!("{:.0}", progress * 100.0))],
                    ))
                    .font(theme.ui_font(11.0, 700.0))
                    .color(theme.accent()),
                );
            } else if layer.tone_changed {
                lrow = lrow.child(
                    text(tr("app.toneEdited"))
                        .font(theme.ui_font(11.0, 600.0))
                        .color(theme.warning()),
                );
            }

            if layer.has_original {
                lrow = lrow.child(skinned_button(
                    &format!("loop/rev/{}", layer.id),
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    narrow_icon("ui-undo"),
                    Some(tr("app.revertTone")),
                    None,
                    24.0,
                    11.0,
                    false,
                    move |s| {
                        s.proto
                            .send("retoneLooperLayer", json!({ "layerIds": [lid6], "revert": true }));
                    },
                ));
            }

            lrow = lrow
                .child(spacer())
                .child(
                    row()
                        .gap(4.0)
                        .center_y()
                        .child(
                            text(tr("common.level"))
                                .font(theme.ui_font(11.0, 600.0))
                                .color(theme.text_muted()),
                        )
                        .child(
                            h_slider(
                                &format!("loop/lvl/{}", layer.id),
                                theme,
                                68.0,
                                level_norm,
                                0.5,
                                move |s, n| {
                                    let v = (n as f64 * 2.0).clamp(0.0, 2.0);
                                    s.proto.set_looper_layer(json!({ "layerId": lid7, "level": v }));
                                },
                            )
                            .help(tr("common.level")),
                        )
                        .child(
                            text(format!("{:.0}%", layer.level * 100.0))
                                .font(theme.ui_font(11.0, 600.0))
                                .color(theme.text_secondary())
                                .w(30.0),
                        ),
                )
                .child(
                    row()
                        .gap(4.0)
                        .center_y()
                        .child(
                            text(tr("common.balance"))
                                .font(theme.ui_font(11.0, 600.0))
                                .color(theme.text_muted()),
                        )
                        .child(
                            h_slider(
                                &format!("loop/bal/{}", layer.id),
                                theme,
                                52.0,
                                bal_norm,
                                0.5,
                                move |s, n| {
                                    let v = (n as f64 * 2.0 - 1.0).clamp(-1.0, 1.0);
                                    s.proto.set_looper_layer(json!({ "layerId": lid8, "balance": v }));
                                },
                            )
                            .help(tr("common.balance")),
                        )
                        .child(
                            text(bal_lbl)
                                .font(theme.ui_font(11.0, 600.0))
                                .color(theme.text_secondary())
                                .w(24.0),
                        ),
                )
                .child(skinned_button(
                    &format!("loop/m/{}", layer.id),
                    theme,
                    &s.assets,
                    if muted { ButtonLook::Unsaved } else { ButtonLook::Tool },
                    None,
                    Some("M"),
                    Some(24.0),
                    24.0,
                    9.5,
                    false,
                    move |s| {
                        s.proto.set_looper_layer(json!({ "layerId": lid2, "muted": !muted }));
                    },
                ))
                .child(skinned_button(
                    &format!("loop/s/{}", layer.id),
                    theme,
                    &s.assets,
                    if solo { ButtonLook::Active } else { ButtonLook::Tool },
                    None,
                    Some("S"),
                    Some(24.0),
                    24.0,
                    9.5,
                    false,
                    move |s| {
                        s.proto.set_looper_layer(json!({ "layerId": lid3, "solo": !solo }));
                    },
                ))
                .children((!layer.recording).then(|| {
                    skinned_button(
                        &format!("loop/riff/{}", layer.id),
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        narrow_icon("ui-jam"),
                        Some(tr("common.riff")),
                        None,
                        24.0,
                        11.0,
                        false,
                        move |s| {
                            s.proto
                                .send("exportLooperLayer", json!({ "layerId": lid9, "as": "riff" }));
                        },
                    )
                }))
                .children((!layer.recording).then(|| {
                    skinned_button(
                        &format!("loop/wav/{}", layer.id),
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        narrow_icon("ui-save"),
                        Some("WAV"),
                        None,
                        24.0,
                        11.0,
                        false,
                        move |s| {
                            s.proto
                                .send("exportLooperLayer", json!({ "layerId": lid4, "as": "wetWav" }));
                        },
                    )
                }))
                .child(skinned_button(
                    &format!("loop/del/{}", layer.id),
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-close"),
                    None,
                    Some(24.0),
                    24.0,
                    10.0,
                    false,
                    move |s| {
                        s.proto.remove_looper_layer(&lid5);
                    },
                ));
            lrow
        });
        layers_col = layers_col.child(lrow);
    }

    if l.layers.is_empty() {
        layers_col = layers_col.child(
            text(tr("looper.noLayersYetPressRec"))
                .font(theme.ui_font(11.0, 500.0))
                .color(theme.text_muted()),
        );
    }

    layers_col
}

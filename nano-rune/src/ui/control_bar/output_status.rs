use super::*;
use crate::ui::scroll_bar::ScrollBar;

pub(super) fn output_status_available() -> [(&'static str, &'static str, &'static str); 10] {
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

pub(super) const OUTPUT_STATUS_DEFAULTS: &[&str] = &["dspLoad", "dspPeak", "latency", "peak", "rms"];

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

pub(super) fn output_status_shows_loudness(items: &[String]) -> bool {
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
                if !peak_db.is_finite() || peak_db <= -119.5 {
                    "-120.0 dBFS".into()
                } else {
                    format!("{peak_db:.1} dBFS")
                }
            }
            "rms" => {
                if !rms_db.is_finite() || rms_db <= -119.5 {
                    "-120.0 dBFS".into()
                } else {
                    format!("{rms_db:.1} dBFS")
                }
            }
            "headroom" => {
                if !peak_db.is_finite() || peak_db <= -119.5 {
                    "120.0 dB".into()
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

    // Four across, as many as fit on a phone.
    let card_w = s.fit_w(403.0);
    let per_row = if card_w < 330.0 { 3 } else { 4 };
    let tile_w = (card_w - 30.0 - 6.0 * (per_row - 1) as f32) / per_row as f32;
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
                .w(tile_w)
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
            (tr_upper("effects.levels"), &["peak", "rms", "headroom"]),
            (tr_upper("common.loudness"), &["momentary", "shortTerm", "integrated"]),
            (
                tr_upper("effects.dsp"),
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

        tile_els.push(
            el().w(tile_w)
                .h(46.0)
                .center_y()
                .help(tr("app.add"))
                .child(icon_dropdown(
                    "out-stat/add",
                    s,
                    theme,
                    "ui-plus",
                    28.0,
                    28.0,
                    12.0,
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
                )),
        );
    }

    let mut tiles_grid = col().w_full().gap(6.0);
    let mut iter = tile_els.into_iter();

    loop {
        let mut r = row().w_full().gap(6.0);
        let mut count = 0usize;

        for _ in 0..per_row {
            if let Some(tile) = iter.next() {
                r = r.child(tile);
                count += 1;
            }
        }

        if count == 0 {
            break;
        }

        tiles_grid = tiles_grid.child(r);
    }

    let card = col()
        .key("out-stat/card")
        .w(card_w)
        .max_h(s.dialog_room())
        .scroll_with_bar(theme)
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

    let x = (s.viewport[0] - 419.0).max(8.0);
    let (ax, ay) = anchored_popover_pos(s, "anchor/out-status", card_w, 320.0, false, x, 152.0);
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

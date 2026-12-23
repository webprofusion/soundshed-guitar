//! The live DSP readout of the effect the panel shows (`dspStatusReadout.ts`).

use crate::app_config;
use crate::app_state::{AppState, DropdownItem};
use crate::i18n::{tr, tr_args, tr_upper};
use crate::model::*;
use crate::theme::{Theme, set_alpha};
use crate::ui::widgets::icon_el;
use rune::{Cursor, El, col, el, row, text};
use serde_json::{Value, json};

/// Shows or hides the readout, and has the engine measure the node's loudness while it shows.
pub fn toggle_dsp_status(s: &mut AppState, node_id: &str) {
    s.effect_dsp_drawer_open = !s.effect_dsp_drawer_open;

    if s.effect_dsp_drawer_open {
        s.proto.watch_loudness("preset", node_id);
    } else {
        s.proto.stop_loudness_watch(0);
    }
}

/// The tiles to show, by id: those stored that are known, each once, or the defaults when nothing
/// is stored (`shownDspStatusItems` in `dspStatusReadout.ts`).
fn shown_items(stored: Option<&Value>, known: &[&str]) -> Vec<String> {
    let Some(stored) = stored.and_then(Value::as_array) else {
        return ["peak", "rms", "processing", "latency"].map(str::to_string).to_vec();
    };
    let mut shown: Vec<String> = Vec::new();

    for id in stored.iter().filter_map(Value::as_str) {
        if known.contains(&id) && !shown.iter().any(|e| e == id) {
            shown.push(id.to_string());
        }
    }

    shown
}

/// The readout's tiles, in the header's middle in place of its level meter. Which show is the
/// setting `ui.dspStatus.items`.
pub fn dsp_status_tiles(s: &AppState, node: &GraphNode, theme: &Theme) -> El {
    let reading = s.levels().nodes.get(&node.id).copied().unwrap_or_default();
    let dp = s.dsp_perf();
    let l = &dp.node_loudness;
    let scoped_key = format!("{}::{}", s.client.active_preset_id, node.id);
    let proc_us = dp
        .node_times_us
        .get(&scoped_key)
        .or_else(|| dp.node_times_us.get(&node.id))
        .copied()
        .unwrap_or(0.0);
    let lat_samp = dp
        .node_latency_samples
        .get(&scoped_key)
        .or_else(|| dp.node_latency_samples.get(&node.id))
        .copied()
        .unwrap_or(0);
    let lat_ms = if dp.sample_rate > 0.0 {
        (lat_samp as f64 / dp.sample_rate) * 1000.0
    } else {
        0.0
    };

    let all_items = [
        ("peak", tr_upper("common.peakAvg"), tr("common.peakAvg")),
        ("rms", tr_upper("common.rmsAvg"), tr("common.rmsAvg")),
        ("headroom", tr_upper("common.headroomAvg"), tr("common.headroomAvg")),
        ("momentary", tr_upper("common.momentary"), tr("common.momentary")),
        ("shortTerm", tr_upper("common.shortTerm"), tr("common.shortTerm")),
        ("integrated", tr_upper("common.integrated"), tr("common.integrated")),
        (
            "processing",
            tr_upper("common.processingAvg"),
            tr("common.processingAvg"),
        ),
        ("latency", tr_upper("common.latency"), tr("common.latency")),
    ];
    let known = all_items.map(|(id, _, _)| id);
    let active_items = shown_items(s.client.ext.app_settings.get(app_config::UI_DSP_STATUS_ITEMS), &known);

    let value_for = |id: &str| -> String {
        match id {
            "peak" => {
                if reading.peak_db <= -119.5 {
                    "-∞ dB".to_string()
                } else {
                    format!("{:.1} dBFS", reading.peak_db)
                }
            }
            "rms" => {
                if reading.rms_db <= -119.5 {
                    "-∞ dB".to_string()
                } else {
                    format!("{:.1} dBFS", reading.rms_db)
                }
            }
            "headroom" => {
                if reading.peak_db <= -119.5 {
                    "∞ dB".to_string()
                } else {
                    format!("{:.1} dB", (-reading.peak_db).max(0.0))
                }
            }
            "momentary" => crate::model_ext::LoudnessReading::fmt_lufs(l.momentary),
            "shortTerm" => crate::model_ext::LoudnessReading::fmt_lufs(l.short_term),
            "integrated" => crate::model_ext::LoudnessReading::fmt_lufs(l.integrated),
            "processing" => format!("{proc_us:.1} µs"),
            "latency" => {
                if lat_samp <= 0 {
                    "—".to_string()
                } else if dp.sample_rate > 0.0 {
                    format!(
                        "{lat_samp} smp{}",
                        tr_args("common.ms", &[("sampleRate", &format!("{lat_ms:.2}"))])
                    )
                } else {
                    format!("{lat_samp} smp")
                }
            }
            _ => "—".to_string(),
        }
    };

    let mut tiles = row()
        .key("eff-dsp")
        .grow(1.0)
        .min_w(0.0)
        .flex_wrap()
        .justify_end()
        .gap(4.0)
        .center_y()
        .label(tr("effects.liveDspStatus"));
    let can_remove = active_items.len() > 1;

    for id in &active_items {
        let lbl = all_items
            .iter()
            .find(|(k, _, _)| *k == id.as_str())
            .map_or(id.as_str(), |(_, l, _)| *l);
        let id_rm = id.clone();
        let cur_list = active_items.clone();
        let mut tile = col()
            .pl(7.0)
            .pr(15.0)
            .py(3.0)
            .gap(1.0)
            .radius(theme.corner(6.0))
            .fill(theme.input())
            .border(1.0, theme.border())
            .child(
                text(lbl)
                    .font(theme.ui_font(7.0, 700.0).tracking(0.7))
                    .color(theme.text_muted()),
            )
            .child(text(value_for(id)).font(theme.ui_font(10.0, 700.0)).color(theme.text()));

        if can_remove {
            tile = tile.child(
                el().key(format!("eff-dsp/rm/{id}"))
                    .pin(None, Some(2.0), Some(2.0), None)
                    .size(11.0, 11.0)
                    .center()
                    .radius(5.5)
                    .hover_fill(set_alpha(theme.text(), 0.14))
                    .cursor(Cursor::Pointer)
                    .help(tr("common.hideMetric"))
                    .on_press(move |s: &mut AppState| {
                        let next: Vec<String> = cur_list.iter().filter(|x| *x != &id_rm).cloned().collect();
                        s.proto
                            .set_app_setting(&mut s.client, app_config::UI_DSP_STATUS_ITEMS, json!(next));
                    })
                    .child(icon_el(&s.assets, "ui-close", 6.5, theme.text_muted())),
            );
        }

        tiles = tiles.child(tile);
    }

    let missing: Vec<(&str, &str)> = all_items
        .iter()
        .copied()
        .filter(|(k, _, _)| !active_items.iter().any(|a| a == k))
        .map(|(k, _, title_lbl)| (k, title_lbl))
        .collect();

    if !missing.is_empty() {
        let cur_list = active_items.clone();
        let mut add_items: Vec<DropdownItem> = Vec::new();
        let mut add_keys: Vec<Option<String>> = Vec::new();
        let groups: [(&str, &[&str]); 3] = [
            (tr_upper("effects.levels"), &["peak", "rms", "headroom"]),
            (tr_upper("common.loudness"), &["momentary", "shortTerm", "integrated"]),
            (tr_upper("effects.dsp"), &["processing", "latency"]),
        ];

        for (gname, gkeys) in groups {
            let entries: Vec<(&str, &str)> = missing.iter().copied().filter(|(k, _)| gkeys.contains(k)).collect();

            if !entries.is_empty() {
                add_items.push(DropdownItem::header(gname));
                add_keys.push(None);

                for (k, lbl) in entries {
                    add_items.push(DropdownItem::new(lbl, false));
                    add_keys.push(Some(k.to_string()));
                }
            }
        }

        tiles = tiles.child(crate::ui::widgets::icon_dropdown(
            "eff-dsp/add",
            s,
            theme,
            "ui-plus",
            24.0,
            26.0,
            11.0,
            add_items,
            move |s, idx| {
                if let Some(Some(k)) = add_keys.get(idx) {
                    let mut next = cur_list.clone();

                    if !next.contains(k) {
                        next.push(k.clone());
                    }

                    s.proto
                        .set_app_setting(&mut s.client, app_config::UI_DSP_STATUS_ITEMS, json!(next));
                }
            },
        ));
    }

    let close = el()
        .key("eff-dsp/close")
        .size(16.0, 16.0)
        .min_w(16.0)
        .center()
        .radius(8.0)
        .fill(set_alpha(theme.text(), 0.08))
        .hover_fill(set_alpha(theme.error(), 0.8))
        .cursor(Cursor::Pointer)
        .help(tr("effects.closeDspStatus"))
        .on_press(|s: &mut AppState| {
            s.effect_dsp_drawer_open = false;
            s.proto.stop_loudness_watch(0);
        })
        .child(icon_el(&s.assets, "ui-close", 8.0, theme.text_secondary()));

    tiles.child(close)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_tiles_read_as_the_webview_reads_them() {
        let known = ["peak", "rms", "processing", "latency", "momentary"];
        let shown = |v: Value| shown_items(Some(&v), &known);
        assert_eq!(
            shown(json!(["latency", "cpu", "peak", "latency", 3])),
            ["latency", "peak"]
        );
        assert!(shown(json!([])).is_empty());
        assert_eq!(shown(json!("peak")).len(), 4);
        assert_eq!(shown_items(None, &known).len(), 4);
    }
}

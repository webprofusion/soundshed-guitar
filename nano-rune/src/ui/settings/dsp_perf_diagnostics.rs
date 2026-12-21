use super::*;

pub(super) fn build_diagnostics_subtab(s: &AppState, theme: &Theme, dp: &crate::model_ext::DspPerfState) -> El {
    let pw = s
        .dynamic_widths
        .get("set_dsp_plot")
        .copied()
        .unwrap_or(760.0)
        .max(280.0);
    let ph = 92.0_f32;
    let max_hist = dp.load_history.iter().copied().fold(0.0_f32, f32::max);
    let y_max = 100.0_f32.max((max_hist * 1.15).ceil());
    let mut sh = Shape::new().view_box(pw, ph);

    for pct in [25.0_f32, 50.0, 75.0] {
        if pct < y_max {
            let y = ph * (1.0 - pct / y_max);
            sh = sh.line([0.0, y], [pw, y], 1.0, LineCap::Butt, theme.plot_grid());
        }
    }

    if y_max > 100.0 {
        let y100 = ph * (1.0 - 100.0 / y_max);
        sh = sh.line(
            [0.0, y100],
            [pw, y100],
            1.0,
            LineCap::Butt,
            set_alpha(theme.error(), 0.7),
        );
    }

    if dp.load_history.len() >= 2 {
        let mut p = Path::new();
        let mut area = Vec::with_capacity(dp.load_history.len() + 2);
        let n = dp.load_history.len();
        area.push([0.0, ph]);

        for (i, &pct) in dp.load_history.iter().enumerate() {
            let x = (i as f32 / (n - 1) as f32) * pw;
            let y = ph * (1.0 - (pct / y_max).clamp(0.0, 1.0));
            area.push([x, y]);

            if i == 0 {
                p = p.move_to([x, y]);
            } else {
                p = p.line_to([x, y]);
            }
        }

        area.push([pw, ph]);
        sh = sh.fill(area, set_alpha(theme.accent(), 0.18));
        sh = sh.stroke_path(&p, 2.0, LineCap::Round, theme.accent());
    }

    let sr = dp.sample_rate.max(s.levels().sample_rate).max(48000.0);
    let rt_us = dp.real_time_us.max(1.0);
    let total_clips: u32 = dp.clip_counts.values().copied().sum();
    let mut table = col().w_full().gap(4.0).child(
        row()
            .w_full()
            .px(10.0)
            .py(2.0)
            .gap(6.0)
            .child(
                text(tr_upper("common.node"))
                    .font(theme.ui_font(9.0, 700.0))
                    .color(theme.text_muted())
                    .grow(1.0),
            )
            .child(
                text(tr_upper("common.ch"))
                    .font(theme.ui_font(9.0, 700.0))
                    .color(theme.text_muted())
                    .w(30.0),
            )
            .child(
                text(tr("settings.peak10s"))
                    .font(theme.ui_font(9.0, 700.0))
                    .color(theme.text_muted())
                    .w(118.0),
            )
            .child(
                text(tr("settings.time"))
                    .font(theme.ui_font(9.0, 700.0))
                    .color(theme.text_muted())
                    .w(62.0),
            )
            .child(
                text("%")
                    .font(theme.ui_font(9.0, 700.0))
                    .color(theme.text_muted())
                    .w(44.0),
            )
            .child(
                text(tr_upper("common.latency"))
                    .font(theme.ui_font(9.0, 700.0))
                    .color(theme.text_muted())
                    .w(96.0),
            )
            .child(
                text(tr("settings.clips"))
                    .font(theme.ui_font(9.0, 700.0))
                    .color(theme.text_muted())
                    .w(56.0),
            ),
    );

    let make_perf_row =
        |label: String, ch: &str, peak_db: f64, peak10_db: Option<f64>, us: f64, lat: i32, clips: u32| {
            let pct = (us / rt_us) * 100.0;
            let lat_node_ms = (lat as f64 / sr) * 1000.0;
            let pk_txt = if peak_db <= -119.0 {
                "—".to_string()
            } else if let Some(p10) = peak10_db.filter(|v| *v > -119.0) {
                format!("{peak_db:.1} ({p10:.1})")
            } else {
                format!("{peak_db:.1} dBFS")
            };
            row()
                .w_full()
                .h(28.0)
                .px(10.0)
                .gap(6.0)
                .center_y()
                .radius(6.0)
                .fill(theme.surface())
                .child(
                    text(label)
                        .font(theme.ui_font(11.0, 600.0))
                        .color(theme.text())
                        .grow(1.0)
                        .truncate(),
                )
                .child(
                    text(ch)
                        .font(theme.ui_font(9.5, 700.0))
                        .color(theme.text_muted())
                        .w(30.0),
                )
                .child(
                    text(pk_txt)
                        .font(theme.ui_font(10.0, 600.0))
                        .color(if peak_db > -0.5 {
                            theme.error()
                        } else {
                            theme.text_secondary()
                        })
                        .w(118.0),
                )
                .child(
                    text(format!("{us:.0} µs"))
                        .font(theme.ui_font(10.0, 600.0))
                        .color(theme.accent())
                        .w(62.0),
                )
                .child(
                    text(format!("{pct:.1}%"))
                        .font(theme.ui_font(10.0, 600.0))
                        .color(if pct > 25.0 {
                            theme.warning()
                        } else {
                            theme.text_secondary()
                        })
                        .w(44.0),
                )
                .child(
                    text(if lat > 0 {
                        tr_args(
                            "settings.ms",
                            &[("lat", &lat), ("latNodeMs", &format!("{:.1}", lat_node_ms))],
                        )
                    } else {
                        "0 smp".to_string()
                    })
                    .font(theme.ui_font(10.0, 500.0))
                    .color(theme.text_muted())
                    .w(96.0),
                )
                .child(if clips > 0 {
                    row()
                        .w(56.0)
                        .gap(4.0)
                        .center_y()
                        .child(el().size(7.0, 7.0).radius(4.0).fill(theme.error()))
                        .child(
                            text(format!("{clips}"))
                                .font(theme.ui_font(10.0, 700.0))
                                .color(theme.error()),
                        )
                } else {
                    text("—")
                        .font(theme.ui_font(10.0, 500.0))
                        .color(theme.text_muted())
                        .w(56.0)
                })
        };

    let ch_badge = |mode: Option<&str>| -> &'static str {
        match mode.unwrap_or("follow") {
            "mono" => "M",
            "monoLeft" | "monoL" => "ML",
            "monoRight" | "monoR" => "MR",
            "stereo" => "ST",
            _ => "F",
        }
    };

    // Kahn topological sort helper for preset graph nodes + split-branch tagging
    fn topo_nodes(preset: &crate::model::Preset) -> Vec<(&crate::model::GraphNode, String)> {
        let mut in_deg: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
        let mut adj: std::collections::HashMap<&str, Vec<&str>> = std::collections::HashMap::new();

        for n in &preset.graph.nodes {
            in_deg.insert(n.id.as_str(), 0);
        }

        for e in &preset.graph.edges {
            adj.entry(e.from.as_str()).or_default().push(e.to.as_str());

            if let Some(d) = in_deg.get_mut(e.to.as_str()) {
                *d += 1;
            }
        }

        let mut q: std::collections::VecDeque<&str> = std::collections::VecDeque::new();

        if in_deg.contains_key(crate::model::INPUT_NODE_ID) {
            q.push_back(crate::model::INPUT_NODE_ID);
        }

        for n in &preset.graph.nodes {
            if in_deg.get(n.id.as_str()).copied().unwrap_or(0) == 0 && n.id != crate::model::INPUT_NODE_ID {
                q.push_back(n.id.as_str());
            }
        }

        let mut branch_lbl: std::collections::HashMap<&str, String> = std::collections::HashMap::new();
        let mut ordered = Vec::new();
        let mut visited = std::collections::HashSet::new();

        while let Some(u) = q.pop_front() {
            if !visited.insert(u) {
                continue;
            }

            if let Some(n) = preset.graph.find_node(u)
                && u != crate::model::INPUT_NODE_ID
                && u != crate::model::OUTPUT_NODE_ID
            {
                ordered.push((n, branch_lbl.get(u).cloned().unwrap_or_default()));
            }

            if let Some(outs) = adj.get(u) {
                let parent_b = branch_lbl.get(u).cloned().unwrap_or_default();
                let split = outs.len() > 1;

                for (oi, &v) in outs.iter().enumerate() {
                    if split {
                        branch_lbl.entry(v).or_insert_with(|| {
                            tr_args("settings.branch", &[("char", &((b'A' + (oi as u8).min(25)) as char))])
                        });
                    } else if !parent_b.is_empty() && in_deg.get(v).copied().unwrap_or(0) <= 1 {
                        branch_lbl.entry(v).or_insert_with(|| parent_b.clone());
                    }

                    if let Some(d) = in_deg.get_mut(v) {
                        *d = d.saturating_sub(1);

                        if *d == 0 {
                            q.push_back(v);
                        }
                    }
                }
            }
        }

        for n in &preset.graph.nodes {
            if !visited.contains(n.id.as_str())
                && n.id != crate::model::INPUT_NODE_ID
                && n.id != crate::model::OUTPUT_NODE_ID
            {
                ordered.push((n, String::new()));
            }
        }

        ordered
    }

    if !dp.sld_roster.is_empty() {
        let mut branch_by_node: std::collections::HashMap<String, String> = std::collections::HashMap::new();

        if let Some(preset) = &s.client.active_preset {
            for (n, br) in topo_nodes(preset) {
                if !br.is_empty() {
                    branch_by_node.insert(n.id.clone(), br);
                }
            }
        }

        for (scope, preset_id, node_id) in &dp.sld_roster {
            let owner = if scope == "pre" || scope == "post" {
                scope.as_str()
            } else {
                preset_id.as_str()
            };
            let scoped = format!("{owner}::{node_id}");
            let us = dp
                .node_times_us
                .get(&scoped)
                .or_else(|| dp.node_times_us.get(node_id))
                .copied()
                .unwrap_or(0.0);
            let lat = dp
                .node_latency_samples
                .get(&scoped)
                .or_else(|| dp.node_latency_samples.get(node_id))
                .copied()
                .unwrap_or(0);
            let clips = dp
                .clip_counts
                .get(&scoped)
                .or_else(|| dp.clip_counts.get(node_id))
                .copied()
                .unwrap_or(0);
            let lvl = s
                .levels()
                .nodes
                .get(&scoped)
                .or_else(|| s.levels().nodes.get(node_id))
                .copied()
                .unwrap_or_default();
            let pk10 = dp.node_peak_10s.get(&scoped).map(|(p, _)| *p);
            let friendly_global_node = |raw: &str| -> String {
                match raw {
                    "__input__" => tr("common.input").to_string(),
                    "__output__" => tr("common.output").to_string(),
                    "global_gate" => tr("common.noiseGate").to_string(),
                    "global_pickup" => tr("common.pickupMatch").to_string(),
                    "global_transpose" => tr("common.transpose").to_string(),
                    "global_eq" => tr("common.globalEq").to_string(),
                    "global_doubler" => tr("common.doubler").to_string(),
                    "global_limiter" => tr("settings.outputLimiter").to_string(),
                    other => other.to_string(),
                }
            };
            let (label, ch) = if scope == "pre" {
                let nice = friendly_global_node(node_id);
                (tr_args("settings.globalPre", &[("nodeId", &nice)]), "M")
            } else if scope == "post" {
                let nice = friendly_global_node(node_id);
                (tr_args("settings.globalPost", &[("nodeId", &nice)]), "ST")
            } else if let Some(preset) = s.client.active_preset.as_ref().filter(|p| p.id == *preset_id) {
                let node_opt = preset.graph.find_node(node_id);
                let base = node_opt
                    .map(|n| s.client.node_display_name(n))
                    .unwrap_or_else(|| node_id.clone());
                let br = branch_by_node
                    .get(node_id)
                    .map(|b| format!(" [{b}]"))
                    .unwrap_or_default();
                let ch_m = ch_badge(node_opt.map(|n| n.channel_mode.as_str()).filter(|m| !m.is_empty()));
                (format!("{base}{br}"), ch_m)
            } else {
                let pname = s
                    .client
                    .preset_list
                    .iter()
                    .find(|p| p.id == *preset_id)
                    .map(|p| p.name.as_str())
                    .unwrap_or(preset_id.as_str());
                (format!("[{pname}] {node_id}"), "ST")
            };
            table = table.child(make_perf_row(label, ch, lvl.peak_db, pk10, us, lat, clips));
        }
    } else {
        let pre_us = dp
            .node_times_us
            .get("globalPre")
            .or_else(|| dp.node_times_us.get("global::pre"))
            .copied()
            .unwrap_or(0.0);
        let pre_lat = dp
            .node_latency_samples
            .get("globalPre")
            .or_else(|| dp.node_latency_samples.get("global::pre"))
            .copied()
            .unwrap_or(0);
        let post_us = dp
            .node_times_us
            .get("globalPost")
            .or_else(|| dp.node_times_us.get("global::post"))
            .copied()
            .unwrap_or(0.0);
        let post_lat = dp
            .node_latency_samples
            .get("globalPost")
            .or_else(|| dp.node_latency_samples.get("global::post"))
            .copied()
            .unwrap_or(0);

        if pre_us > 0.0 || pre_lat > 0 {
            table = table.child(make_perf_row(
                tr("settings.globalPreGateTransposePickup").to_string(),
                "M",
                s.levels().input.peak_db,
                Some(dp.input_raw_peak_10s),
                pre_us,
                pre_lat,
                0,
            ));
        }

        if let Some(preset) = &s.client.active_preset {
            for (node, br) in topo_nodes(preset) {
                let scoped = format!("{}::{}", preset.id, node.id);
                let us = dp
                    .node_times_us
                    .get(&scoped)
                    .or_else(|| dp.node_times_us.get(&node.id))
                    .copied()
                    .unwrap_or(0.0);
                let lat = dp
                    .node_latency_samples
                    .get(&scoped)
                    .or_else(|| dp.node_latency_samples.get(&node.id))
                    .copied()
                    .unwrap_or(0);
                let clips = dp
                    .clip_counts
                    .get(&scoped)
                    .or_else(|| dp.clip_counts.get(&node.id))
                    .copied()
                    .unwrap_or(0);
                let lvl = s
                    .levels()
                    .nodes
                    .get(&scoped)
                    .or_else(|| s.levels().nodes.get(&node.id))
                    .copied()
                    .unwrap_or_default();
                let pk10 = dp.node_peak_10s.get(&scoped).map(|(p, _)| *p);
                let base = s.client.node_display_name(node);
                let lbl = if br.is_empty() { base } else { format!("{base} [{br}]") };
                let ch_m = ch_badge((!node.channel_mode.is_empty()).then_some(node.channel_mode.as_str()));
                table = table.child(make_perf_row(lbl, ch_m, lvl.peak_db, pk10, us, lat, clips));
            }
        }

        if s.client.ext.mixer.active_preset_ids.len() > 1 {
            for pid in &s.client.ext.mixer.active_preset_ids {
                let rname = s
                    .client
                    .preset_list
                    .iter()
                    .find(|p| p.id == *pid)
                    .map(|p| p.name.clone())
                    .unwrap_or_else(|| pid.clone());
                let rig_us: f64 = dp
                    .node_times_us
                    .iter()
                    .filter(|(k, _)| k.starts_with(&format!("{pid}::")))
                    .map(|(_, v)| *v)
                    .sum();
                let rig_lat: i32 = dp
                    .node_latency_samples
                    .iter()
                    .filter(|(k, _)| k.starts_with(&format!("{pid}::")))
                    .map(|(_, v)| *v)
                    .sum();
                table = table.child(make_perf_row(
                    tr_args("settings.multiRig", &[("rname", &rname)]),
                    "ST",
                    -120.0,
                    None,
                    rig_us,
                    rig_lat,
                    0,
                ));
            }
        }

        if post_us > 0.0 || post_lat > 0 {
            table = table.child(make_perf_row(
                tr("settings.globalPostEqDoublerLimiter").to_string(),
                "ST",
                s.levels().output.peak_db,
                None,
                post_us,
                post_lat,
                0,
            ));
        }
    }

    // Visual DSP real-time budget bar (responsive width)
    let budget_w = s
        .dynamic_widths
        .get("set_dsp_budget")
        .copied()
        .unwrap_or(720.0)
        .max(160.0);
    let budget_frac = (dp.dsp_load_percent / 100.0).clamp(0.0, 1.0) as f32;
    let budget_col = if dp.dsp_load_percent > 80.0 {
        theme.error()
    } else if dp.dsp_load_percent > 50.0 {
        theme.warning()
    } else {
        theme.success()
    };
    let rt_label = if dp.real_time_us > 0.0 {
        tr_args(
            "settings.sSRealTimeBudget",
            &[
                ("totalProcessingUs", &format!("{:.0}", dp.total_processing_us)),
                ("realTimeUs", &format!("{:.0}", dp.real_time_us)),
                ("dspLoadPercent", &format!("{:.1}", dp.dsp_load_percent)),
            ],
        )
    } else {
        tr_args(
            "settings.dspLoad2",
            &[("dspLoadPercent", &format!("{:.1}", dp.dsp_load_percent))],
        )
    };

    let designed_pk = s.client.active_preset.as_ref().and_then(|p| p.designed_peak_input_dbfs);
    let in_headroom = (-s.levels().input.peak_db).clamp(0.0, 120.0);
    let out_headroom = (-s.levels().output.peak_db).clamp(0.0, 120.0);
    let in_clipped = s.levels().input.clipped || dp.clip_counts.get("__input__").copied().unwrap_or(0) > 0;
    let out_clipped = s.levels().output.clipped || dp.clip_counts.get("__output__").copied().unwrap_or(0) > 0;
    let sig_diag = row()
        .w_full()
        .gap(10.0)
        .flex_wrap()
        .center_y()
        .child(
            row()
                .gap(4.0)
                .center_y()
                .child(
                    el().size(7.0, 7.0)
                        .radius(4.0)
                        .fill(if in_clipped { theme.error() } else { theme.success() }),
                )
                .child(
                    text(tr_args(
                        "settings.inDbfsHrDbRms",
                        &[
                            ("peakDb", &format!("{:.1}", s.levels().input.peak_db)),
                            ("inHeadroom", &format!("{:.1}", in_headroom)),
                            ("rmsDb", &format!("{:.1}", s.levels().input.rms_db)),
                        ],
                    ))
                    .font(theme.ui_font(10.5, 600.0))
                    .color(theme.text_secondary()),
                ),
        )
        .child(
            row()
                .gap(4.0)
                .center_y()
                .child(
                    el().size(7.0, 7.0)
                        .radius(4.0)
                        .fill(if out_clipped { theme.error() } else { theme.success() }),
                )
                .child(
                    text(tr_args(
                        "settings.outDbfsHrDb",
                        &[
                            ("peakDb", &format!("{:.1}", s.levels().output.peak_db)),
                            ("outHeadroom", &format!("{:.1}", out_headroom)),
                        ],
                    ))
                    .font(theme.ui_font(10.5, 600.0))
                    .color(theme.text_secondary()),
                ),
        )
        .child(
            text(tr_args(
                "settings.10sRawInPeakDbfs",
                &[("peak", &format!("{:.1}", dp.input_raw_peak_10s))],
            ))
            .font(theme.ui_font(10.5, 600.0))
            .color(theme.text_muted()),
        )
        .child(if let Some(dpk) = designed_pk {
            text(tr_args(
                "settings.presetTargetInDbfs",
                &[("dpk", &format!("{:.1}", dpk))],
            ))
            .font(theme.ui_font(10.5, 600.0))
            .color(theme.accent())
        } else {
            el()
        })
        .child(
            text(tr_args("settings.totalClips", &[("totalClips", &total_clips)]))
                .font(theme.ui_font(10.5, 700.0))
                .color(if total_clips > 0 {
                    theme.error()
                } else {
                    theme.success()
                }),
        );

    section_card(
        tr("settings.liveDspDiagnostics"),
        theme,
        col()
            .w_full()
            .gap(10.0)
            .child(
                col()
                    .w_full()
                    .gap(4.0)
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .flex_wrap()
                            .child(
                                text(tr("settings.realTimeBudget"))
                                    .font(theme.ui_font(9.5, 700.0).tracking(0.8))
                                    .color(theme.text_muted()),
                            )
                            .child(spacer())
                            .child(text(rt_label).font(theme.ui_font(10.5, 600.0)).color(budget_col)),
                    )
                    .child(
                        el().w_full()
                            .h(10.0)
                            .radius(5.0)
                            .fill(theme.input())
                            .on_layout_tx(|s: &mut AppState, r, tx| {
                                if (s.dynamic_widths.get("set_dsp_budget").copied().unwrap_or(0.0) - r[2]).abs() > 1.0 {
                                    s.dynamic_widths.insert("set_dsp_budget".to_string(), r[2]);
                                } else {
                                    tx.live_only();
                                }
                            })
                            .child(el().w(budget_w * budget_frac).h(10.0).radius(5.0).fill(budget_col)),
                    ),
            )
            .child(sig_diag)
            .child(
                el().w_full()
                    .h(ph)
                    .radius(6.0)
                    .fill(theme.input())
                    .on_layout_tx(|s: &mut AppState, r, tx| {
                        if (s.dynamic_widths.get("set_dsp_plot").copied().unwrap_or(0.0) - r[2]).abs() > 1.0 {
                            s.dynamic_widths.insert("set_dsp_plot".to_string(), r[2]);
                        } else {
                            tx.live_only();
                        }
                    })
                    .child(canvas(sh).w_full().h(ph))
                    .child(
                        el().absolute(6.0, 3.0).child(
                            text(format!("0 – {y_max:.0}%"))
                                .font(theme.ui_font(9.0, 600.0))
                                .color(theme.text_muted()),
                        ),
                    ),
            )
            .child(
                text(tr("settings.perNodeProcessingLatency"))
                    .font(theme.ui_font(9.5, 700.0).tracking(0.8))
                    .color(theme.text_muted()),
            )
            .child(if s.viewport[0] < 760.0 {
                // Its columns keep their widths, so a small window scrolls it sideways.
                row()
                    .key("set/perf-table")
                    .w_full()
                    .min_w(0.0)
                    .scroll_x()
                    .child(table.w(640.0))
            } else {
                table
            }),
    )
}

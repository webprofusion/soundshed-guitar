use super::*;

pub(super) fn build_diagnostics_subtab(s: &AppState, theme: &Theme, dp: &crate::model_ext::DspPerfState) -> El {
    let pw = s
        .dynamic_widths
        .get("set_dsp_plot")
        .copied()
        .unwrap_or(760.0)
        .max(280.0);
    let ph = 200.0_f32;
    // The dark theme draws its plot in green, the rest in their accent.
    let line = if theme.id() == "dark" {
        theme.success()
    } else {
        theme.accent()
    };
    let grid = set_alpha(rune::Color::WHITE, 0.16);
    let max_hist = dp.load_history.iter().copied().fold(0.0_f32, f32::max);
    let y_max = 100.0_f32.max((max_hist * 1.15).ceil());
    let mut sh = Shape::new().view_box(pw, ph);

    for pct in [25.0_f32, 50.0, 75.0] {
        if pct < y_max {
            let y = ph * (1.0 - pct / y_max);
            let mut x = 0.0;

            while x < pw {
                sh = sh.line([x, y], [(x + 5.0).min(pw), y], 1.0, LineCap::Butt, grid);
                x += 10.0;
            }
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
        sh = sh.fill(area, set_alpha(line, 0.18));
        sh = sh.stroke_path(&p, 2.0, LineCap::Round, line);
    }

    let total_clips: u32 = dp.clip_counts.values().copied().sum();
    let table = dsp_node_table::build_node_table(s, theme, dp);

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

    let sig_diag = dsp_perf_signal::build_signal_diagnostics_card(s, theme, dp, total_clips);
    let per_node_peaks = dsp_perf_signal::build_per_node_peaks_bar(s, theme, dp);

    section_card(
        tr("settings.liveDspDiagnostics"),
        theme,
        col()
            .w_full()
            .gap(10.0)
            .children(setting_hint(tr("settings.signalLevelsHeadroomAndClipping"), theme))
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
                    .fill(rune::Color::BLACK)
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
                                .color(set_alpha(rune::Color::WHITE, 0.6)),
                        ),
                    ),
            )
            .child(
                text(tr("settings.perNodeProcessingLatency"))
                    .font(theme.ui_font(9.5, 700.0).tracking(0.8))
                    .color(theme.text_muted()),
            )
            .child(per_node_peaks)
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

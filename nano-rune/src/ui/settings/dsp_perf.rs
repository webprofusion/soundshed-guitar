use super::*;

pub(super) fn build_dsp_performance_tab(s: &AppState, theme: &Theme) -> El {
    use crate::app_state::PerfSubTab;
    // Only subscribe to live DSP telemetry ticks while on the Diagnostics subtab; the static
    // Processing and Levels subtabs still display the latest snapshot in the summary tiles above
    // without rebuilding on every meter tick.
    let dp = if s.settings_perf_subtab == PerfSubTab::Diagnostics {
        s.dsp_perf()
    } else {
        &s.client.ext.dsp_perf
    };
    let lat_ms = if dp.sample_rate > 0.0 {
        (dp.total_latency_samples as f64 / dp.sample_rate) * 1000.0
    } else {
        0.0
    };

    let sub_btn = |tab: PerfSubTab, lbl: &'static str| {
        pill_tab(
            &format!("set/perf/{}", tab.as_usize()),
            theme,
            lbl,
            s.settings_perf_subtab == tab,
            move |s: &mut AppState| s.settings_perf_subtab = tab,
        )
    };

    let summary_tile = |lbl: &str, val: String, accent: Color| {
        col()
            .grow(1.0)
            .min_w(0.0)
            .padding(12.0)
            .gap(4.0)
            .radius(8.0)
            .fill(theme.card())
            .border(1.0, theme.border())
            .child(
                text(lbl)
                    .font(theme.ui_font(9.0, 700.0).tracking(0.8))
                    .color(theme.text_muted()),
            )
            .child(
                text(val)
                    .font(theme.title_font(if s.is_narrow() { 14.0 } else { 18.0 }))
                    .color(accent)
                    .w_full()
                    .wrap(),
            )
    };

    let sub_body = match s.settings_perf_subtab {
        PerfSubTab::Diagnostics => dsp_perf_diagnostics::build_diagnostics_subtab(s, theme, dp),
        PerfSubTab::Processing => dsp_perf_settings::build_processing_subtab(s, theme),
        PerfSubTab::LevelsSwitching => dsp_perf_settings::build_levels_subtab(s, theme),
    };

    col()
        .w_full()
        .gap(12.0)
        .child(
            col()
                .w_full()
                .max_w(1080.0)
                .gap(4.0)
                .child(
                    text(tr("settings.dspPerformance"))
                        .font(theme.title_font(16.0))
                        .color(theme.text()),
                )
                .child(
                    text(tr("settings.dspLoadIsTheShare"))
                        .font(theme.ui_font(11.0, 400.0))
                        .color(theme.text_muted())
                        .w_full()
                        .wrap(),
                ),
        )
        .child({
            let load_col = |pct: f64| {
                if pct >= 85.0 {
                    theme.error()
                } else if pct >= 60.0 {
                    theme.warning()
                } else {
                    theme.success()
                }
            };
            row()
                .w_full()
                .max_w(1080.0)
                .gap(10.0)
                .child(summary_tile(
                    tr("settings.dspLoadCaps"),
                    format!("{:.1}%", dp.dsp_load_percent),
                    load_col(dp.dsp_load_percent),
                ))
                .child(summary_tile(
                    tr("settings.peakLoadCaps"),
                    format!("{:.1}%", dp.peak_dsp_load_percent),
                    load_col(dp.peak_dsp_load_percent),
                ))
                .child(summary_tile(
                    tr_upper("settings.chainLatency"),
                    tr_args(
                        "common.samplesMs",
                        &[
                            ("latencySamples", &dp.total_latency_samples),
                            ("latencyMs", &format!("{:.2}", lat_ms)),
                        ],
                    ),
                    theme.info_col(),
                ))
        })
        .child(
            row()
                .w_full()
                .gap(6.0)
                .flex_wrap()
                .child(sub_btn(PerfSubTab::Diagnostics, tr("common.diagnostics")))
                .child(sub_btn(PerfSubTab::Processing, tr("settings.processing")))
                .child(sub_btn(PerfSubTab::LevelsSwitching, tr("settings.levelsSwitching"))),
        )
        .child(sub_body)
}

// ── Tab 3: User Interface (Interface / 21 Canonical Feature Flags) ─────────────

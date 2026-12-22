use super::*;

/// Structured Signal Diagnostics card (8 labelled Input/Output Peak, RMS, Headroom, Clipping figures).
pub(super) fn build_signal_diagnostics_card(
    s: &AppState,
    theme: &Theme,
    dp: &crate::model_ext::DspPerfState,
    total_clips: u32,
) -> El {
    let in_headroom = (-s.levels().input.peak_db).clamp(0.0, 120.0);
    let out_headroom = (-s.levels().output.peak_db).clamp(0.0, 120.0);
    let in_clips = dp.clip_counts.get("__input__").copied().unwrap_or(0);
    let out_clips = dp.clip_counts.get("__output__").copied().unwrap_or(0);
    let in_clipped = s.levels().input.clipped || in_clips > 0;
    let out_clipped = s.levels().output.clipped || out_clips > 0;

    let diag_cell = |lbl: &str, val: String, col_val: Color| {
        row()
            .grow(1.0)
            .min_w(160.0)
            .px(8.0)
            .py(6.0)
            .gap(6.0)
            .center_y()
            .radius(6.0)
            .fill(theme.surface())
            .child(text(lbl).font(theme.ui_font(10.0, 500.0)).color(theme.text_muted()))
            .child(spacer())
            .child(text(val).font(theme.ui_font(10.5, 700.0)).color(col_val))
    };

    let clip_cell = |lbl: &str, clipped: bool, cnt: u32| {
        let dot_col = if clipped { theme.error() } else { theme.success() };
        let txt = if clipped {
            tr_args("common.clipping", &[("clipCount", &cnt.max(1))])
        } else {
            tr("common.ok").to_string()
        };
        row()
            .grow(1.0)
            .min_w(160.0)
            .px(8.0)
            .py(6.0)
            .gap(6.0)
            .center_y()
            .radius(6.0)
            .fill(theme.surface())
            .child(text(lbl).font(theme.ui_font(10.0, 500.0)).color(theme.text_muted()))
            .child(spacer())
            .child(el().size(7.0, 7.0).radius(3.5).fill(dot_col))
            .child(text(txt).font(theme.ui_font(10.5, 700.0)).color(dot_col))
    };

    col()
        .w_full()
        .padding(10.0)
        .gap(8.0)
        .radius(8.0)
        .fill(theme.input())
        .border(1.0, theme.border())
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    text(tr("settings.signalDiagnostics"))
                        .font(theme.ui_font(11.0, 700.0))
                        .color(theme.text()),
                )
                .child(
                    el().px(6.0)
                        .py(2.0)
                        .radius(4.0)
                        .fill(set_alpha(theme.success(), 0.16))
                        .child(
                            text(tr("common.enabled"))
                                .font(theme.ui_font(9.0, 700.0))
                                .color(theme.success()),
                        ),
                )
                .child(spacer())
                .child(
                    text(tr_args("settings.totalClips", &[("totalClips", &total_clips)]))
                        .font(theme.ui_font(10.5, 700.0))
                        .color(if total_clips > 0 {
                            theme.error()
                        } else {
                            theme.success()
                        }),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .flex_wrap()
                .child(diag_cell(
                    tr("settings.inputPeak"),
                    format!("{:.1} dBFS", s.levels().input.peak_db),
                    theme.text(),
                ))
                .child(diag_cell(
                    tr("settings.inputRms"),
                    format!("{:.1} dBFS", s.levels().input.rms_db),
                    theme.text_secondary(),
                ))
                .child(diag_cell(
                    tr("settings.inputHeadroom"),
                    format!("{in_headroom:.1} dB"),
                    theme.text_secondary(),
                ))
                .child(clip_cell(tr("settings.inputClipping"), in_clipped, in_clips)),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .flex_wrap()
                .child(diag_cell(
                    tr("settings.outputPeak"),
                    format!("{:.1} dBFS", s.levels().output.peak_db),
                    theme.text(),
                ))
                .child(diag_cell(
                    tr("settings.outputRms"),
                    format!("{:.1} dBFS", s.levels().output.rms_db),
                    theme.text_secondary(),
                ))
                .child(diag_cell(
                    tr("settings.outputHeadroom"),
                    format!("{out_headroom:.1} dB"),
                    theme.text_secondary(),
                ))
                .child(clip_cell(tr("settings.outputClipping"), out_clipped, out_clips)),
        )
}

/// Summary line above the Per-Node Diagnostics table: Preset Designed Peak Input + 10s Raw Input Peak.
pub(super) fn build_per_node_peaks_bar(s: &AppState, theme: &Theme, dp: &crate::model_ext::DspPerfState) -> El {
    let designed_pk = s.client.active_preset.as_ref().and_then(|p| p.designed_peak_input_dbfs);
    row()
        .w_full()
        .gap(14.0)
        .flex_wrap()
        .center_y()
        .child(
            row()
                .gap(5.0)
                .center_y()
                .child(
                    text(tr("settings.presetDesignedPeakInput"))
                        .font(theme.ui_font(10.5, 500.0))
                        .color(theme.text_muted()),
                )
                .child(
                    text(
                        designed_pk
                            .map(|v| format!("{v:.1} dBFS"))
                            .unwrap_or_else(|| "—".to_string()),
                    )
                    .font(theme.ui_font(10.5, 700.0))
                    .color(if designed_pk.is_some() {
                        theme.accent()
                    } else {
                        theme.text_muted()
                    }),
                ),
        )
        .child(
            row()
                .gap(5.0)
                .center_y()
                .child(
                    text(tr("settings.currentRawInputPeak10s"))
                        .font(theme.ui_font(10.5, 500.0))
                        .color(theme.text_muted()),
                )
                .child(
                    text(format!("{:.1} dBFS", dp.input_raw_peak_10s))
                        .font(theme.ui_font(10.5, 700.0))
                        .color(theme.text()),
                ),
        )
}

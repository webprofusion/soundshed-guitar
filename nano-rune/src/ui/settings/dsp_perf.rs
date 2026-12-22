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

    let hinted_setting_row = |title: &str, hint: &str, control: El| {
        col()
            .w_full()
            .gap(4.0)
            .child(
                row()
                    .w_full()
                    .center_y()
                    .child(text(title).font(theme.ui_font(12.0, 600.0)).color(theme.text()))
                    .child(spacer())
                    .child(control),
            )
            .child(
                text(hint)
                    .font(theme.ui_font(10.0, 400.0))
                    .color(theme.text_muted())
                    .w_full()
                    .wrap(),
            )
    };

    let sub_body = match s.settings_perf_subtab {
        PerfSubTab::Diagnostics => dsp_perf_diagnostics::build_diagnostics_subtab(s, theme, dp),
        PerfSubTab::Processing => {
            let mc_key = if s.client.ext.environment.standalone {
                app_config::AUDIO_PROCESSING_MULTI_CORE_STANDALONE
            } else {
                app_config::AUDIO_PROCESSING_MULTI_CORE_PLUGIN
            };
            let multicore = s.client.ext.setting_bool(mc_key, s.client.ext.environment.standalone);
            let fast_nam = s.client.ext.setting_bool(
                app_config::AUDIO_NAM_FUSED_ENGINE,
                app_config::AUDIO_NAM_FUSED_ENGINE_DEFAULT,
            );
            let os_idx = s
                .client
                .ext
                .setting_f64(
                    app_config::AUDIO_NAM_OVERSAMPLING,
                    app_config::AUDIO_NAM_OVERSAMPLING_DEFAULT as f64,
                )
                .round() as i32;
            let aa_idx = s
                .client
                .ext
                .setting_f64(
                    app_config::AUDIO_NAM_ANTI_ALIAS_PHASE,
                    app_config::AUDIO_NAM_ANTI_ALIAS_PHASE_DEFAULT as f64,
                )
                .round() as i32;
            let slim = s.client.ext.setting_f64(
                app_config::AUDIO_NAM_SLIMMABLE_SIZE,
                app_config::AUDIO_NAM_SLIMMABLE_SIZE_DEFAULT,
            );

            let mut os_row = row().gap(6.0).center_y();

            for (idx, lbl) in [
                (0, tr("common.off")),
                (1, "2x"),
                (2, "4x"),
                (3, "8x"),
                (4, "16x"),
                (5, "32x"),
            ] {
                os_row = os_row.child(skinned_button(
                    &format!("set/os/{idx}"),
                    theme,
                    &s.assets,
                    if os_idx == idx {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    None,
                    Some(lbl),
                    None,
                    26.0,
                    10.5,
                    false,
                    move |s| {
                        s.proto
                            .set_app_setting(&mut s.client, app_config::AUDIO_NAM_OVERSAMPLING, json!(idx));
                    },
                ));
            }

            let mut aa_row = row().gap(6.0).center_y();

            for (idx, lbl) in [
                (0, tr("settings.minimumPhase")),
                (1, tr("settings.linearShort")),
                (2, tr("settings.linearLong")),
            ] {
                aa_row = aa_row.child(skinned_button(
                    &format!("set/aa/{idx}"),
                    theme,
                    &s.assets,
                    if aa_idx == idx {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    None,
                    Some(lbl),
                    None,
                    26.0,
                    10.5,
                    false,
                    move |s| {
                        s.proto
                            .set_app_setting(&mut s.client, app_config::AUDIO_NAM_ANTI_ALIAS_PHASE, json!(idx));
                    },
                ));
            }

            let mut qual_row = row().gap(8.0).center_y();
            qual_row = qual_row
                .child(h_slider(
                    "set/slim-slider",
                    theme,
                    160.0,
                    slim.clamp(0.0, 1.0) as f32,
                    1.0,
                    |s, n| {
                        let v = ((n as f64) * 100.0).round() / 100.0;
                        s.proto
                            .set_app_setting(&mut s.client, app_config::AUDIO_NAM_SLIMMABLE_SIZE, json!(v));
                    },
                ))
                .child(
                    text(format!("{:.0}%", slim * 100.0))
                        .font(theme.ui_font(11.0, 600.0))
                        .color(theme.text())
                        .w(38.0),
                );

            for (q, lbl) in [(0.25, "25%"), (0.5, "50%"), (0.75, "75%"), (1.0, "100%")] {
                qual_row = qual_row.child(skinned_button(
                    &format!("set/slim/{lbl}"),
                    theme,
                    &s.assets,
                    if (slim - q).abs() < 0.03 {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    None,
                    Some(lbl),
                    None,
                    24.0,
                    10.0,
                    false,
                    move |s| {
                        s.proto
                            .set_app_setting(&mut s.client, app_config::AUDIO_NAM_SLIMMABLE_SIZE, json!(q));
                    },
                ));
            }

            section_card(
                tr("settings.dspProcessing"),
                theme,
                col()
                    .w_full()
                    .gap(12.0)
                    .child(setting_toggle_row(
                        "set/mc",
                        tr("settings.useMultipleCpuCores"),
                        tr("settings.spreadsHeavyChainsStereoNam"),
                        multicore,
                        theme,
                        move |s| {
                            s.proto.set_app_setting(&mut s.client, mc_key, json!(!multicore));
                        },
                    ))
                    .child(setting_toggle_row(
                        "set/fast-nam",
                        tr("settings.fastNamEngine"),
                        tr("settings.runsNamAmpAndEffect"),
                        fast_nam,
                        theme,
                        move |s| {
                            s.proto.set_app_setting(
                                &mut s.client,
                                app_config::AUDIO_NAM_FUSED_ENGINE,
                                json!(!fast_nam),
                            );
                        },
                    ))
                    .child(hinted_setting_row(
                        tr("settings.namOversampling"),
                        tr("settings.rendersNamModelsAtA"),
                        os_row,
                    ))
                    .child(hinted_setting_row(
                        tr("settings.antiAliasingFilter"),
                        tr("settings.antiAliasFilterForThe"),
                        aa_row,
                    ))
                    .child(hinted_setting_row(
                        tr("settings.namProcessingQuality"),
                        tr("settings.adjustQualityWhileWatchingDsp"),
                        qual_row,
                    )),
            )
        }
        PerfSubTab::LevelsSwitching => {
            let limiter = s.client.ext.setting_bool(
                app_config::AUDIO_DSP_OUTPUT_LIMITER_ENABLED,
                app_config::AUDIO_DSP_OUTPUT_LIMITER_ENABLED_DEFAULT,
            );
            let mono_full = s.client.ext.setting_bool(
                app_config::AUDIO_DSP_MONO_OUTPUT_UNITY,
                app_config::AUDIO_DSP_MONO_OUTPUT_UNITY_DEFAULT,
            );
            let nam_cal = s.client.ext.setting_bool(
                app_config::AUDIO_NAM_AUTO_INPUT_CALIBRATION,
                app_config::AUDIO_NAM_AUTO_INPUT_CALIBRATION_DEFAULT,
            );
            let tail_bars = s
                .client
                .ext
                .setting_f64(
                    app_config::AUDIO_PRESET_SWITCH_TAIL_BARS,
                    app_config::AUDIO_PRESET_SWITCH_TAIL_BARS_DEFAULT as f64,
                )
                .round() as i32;
            let ceil_db = s.client.ext.setting_f64(
                app_config::AUDIO_DSP_OUTPUT_PROTECTION_CEILING_DBFS,
                app_config::AUDIO_DSP_OUTPUT_PROTECTION_CEILING_DBFS_DEFAULT,
            );
            let iface_dbu = s.client.ext.setting_f64(
                app_config::AUDIO_NAM_INTERFACE_CALIBRATION_LEVEL_DBU,
                app_config::AUDIO_NAM_INTERFACE_CALIBRATION_LEVEL_DBU_DEFAULT,
            );

            let tail_opts: Vec<i32> = (app_config::AUDIO_PRESET_SWITCH_TAIL_BARS_MIN
                ..=app_config::AUDIO_PRESET_SWITCH_TAIL_BARS_MAX)
                .collect();
            let tail_label = |b: i32| -> String {
                if b == 0 {
                    tr("common.off").to_string()
                } else {
                    tr_args("looper.bars", &[("count", &b)])
                }
            };
            let cur_tail_lbl = tail_label(tail_bars);
            let tail_items: Vec<DropdownItem> = tail_opts
                .iter()
                .map(|&b| DropdownItem::new(tail_label(b), tail_bars == b))
                .collect();
            let tails_dd = dropdown(
                "set/tail-dd",
                s,
                theme,
                &cur_tail_lbl,
                Some(140.0),
                28.0,
                tail_items,
                move |s, idx| {
                    if let Some(&b) = tail_opts.get(idx) {
                        s.proto
                            .set_app_setting(&mut s.client, app_config::AUDIO_PRESET_SWITCH_TAIL_BARS, json!(b));
                    }
                },
            );

            section_card(
                tr_upper("settings.levelsSwitching"),
                theme,
                col()
                    .w_full()
                    .gap(12.0)
                    .child(hinted_setting_row(
                        tr("settings.carryDelayReverbTails"),
                        tr("settings.letsThePresetYouJust"),
                        tails_dd,
                    ))
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .gap(6.0)
                            .child(
                                col()
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .gap(2.0)
                                    .child(
                                        text(tr("settings.outputProtectionCeiling"))
                                            .font(theme.ui_font(12.0, 600.0))
                                            .color(theme.text()),
                                    )
                                    .child(
                                        text(tr("settings.theLevelTheOutputLimiter"))
                                            .font(theme.ui_font(10.0, 400.0))
                                            .color(theme.text_muted())
                                            .w_full()
                                            .wrap(),
                                    ),
                            )
                            .child(skinned_button(
                                "set/ceil-dn5",
                                theme,
                                &s.assets,
                                ButtonLook::Edged,
                                None,
                                Some("-0.5"),
                                None,
                                24.0,
                                10.0,
                                false,
                                move |s| {
                                    let v = ((ceil_db - 0.5).clamp(
                                        app_config::AUDIO_DSP_OUTPUT_PROTECTION_CEILING_DBFS_MIN,
                                        app_config::AUDIO_DSP_OUTPUT_PROTECTION_CEILING_DBFS_MAX,
                                    ) * 10.0)
                                        .round()
                                        / 10.0;
                                    s.proto.set_app_setting(
                                        &mut s.client,
                                        app_config::AUDIO_DSP_OUTPUT_PROTECTION_CEILING_DBFS,
                                        json!(v),
                                    );
                                },
                            ))
                            .child(skinned_button(
                                "set/ceil-dn1",
                                theme,
                                &s.assets,
                                ButtonLook::Edged,
                                None,
                                Some("-0.1"),
                                None,
                                24.0,
                                10.0,
                                false,
                                move |s| {
                                    let v = ((ceil_db - 0.1).clamp(
                                        app_config::AUDIO_DSP_OUTPUT_PROTECTION_CEILING_DBFS_MIN,
                                        app_config::AUDIO_DSP_OUTPUT_PROTECTION_CEILING_DBFS_MAX,
                                    ) * 10.0)
                                        .round()
                                        / 10.0;
                                    s.proto.set_app_setting(
                                        &mut s.client,
                                        app_config::AUDIO_DSP_OUTPUT_PROTECTION_CEILING_DBFS,
                                        json!(v),
                                    );
                                },
                            ))
                            .child(
                                row()
                                    .w(68.0)
                                    .h(24.0)
                                    .px(6.0)
                                    .center_y()
                                    .radius(5.0)
                                    .fill(theme.input())
                                    .border(1.0, theme.border())
                                    .child(
                                        text_input(&s.dsp_ceiling_edit, theme.ui_font(11.0, 600.0))
                                            .single_line()
                                            .label(tr("settings.outputProtectionCeiling"))
                                            .placeholder(format!("{ceil_db:.1}"), theme.text())
                                            .color(theme.text())
                                            .grow(1.0)
                                            .min_w(0.0)
                                            .on_edit(|s: &mut AppState| &mut s.dsp_ceiling_edit)
                                            .on_submit(|s: &mut AppState, _tx| {
                                                if let Ok(raw) = s.dsp_ceiling_edit.text.trim().parse::<f64>()
                                                    && raw.is_finite()
                                                {
                                                    let v = (raw.clamp(
                                                        app_config::AUDIO_DSP_OUTPUT_PROTECTION_CEILING_DBFS_MIN,
                                                        app_config::AUDIO_DSP_OUTPUT_PROTECTION_CEILING_DBFS_MAX,
                                                    ) * 10.0)
                                                        .round()
                                                        / 10.0;
                                                    s.proto.set_app_setting(
                                                        &mut s.client,
                                                        app_config::AUDIO_DSP_OUTPUT_PROTECTION_CEILING_DBFS,
                                                        json!(v),
                                                    );
                                                    s.dsp_ceiling_edit = crate::text_field::TextEdit::new("");
                                                }
                                            })
                                            .on_focus_lost(|s: &mut AppState, _tx| {
                                                if let Ok(raw) = s.dsp_ceiling_edit.text.trim().parse::<f64>()
                                                    && raw.is_finite()
                                                {
                                                    let v = (raw.clamp(
                                                        app_config::AUDIO_DSP_OUTPUT_PROTECTION_CEILING_DBFS_MIN,
                                                        app_config::AUDIO_DSP_OUTPUT_PROTECTION_CEILING_DBFS_MAX,
                                                    ) * 10.0)
                                                        .round()
                                                        / 10.0;
                                                    s.proto.set_app_setting(
                                                        &mut s.client,
                                                        app_config::AUDIO_DSP_OUTPUT_PROTECTION_CEILING_DBFS,
                                                        json!(v),
                                                    );
                                                }

                                                s.dsp_ceiling_edit = crate::text_field::TextEdit::new("");
                                            }),
                                    ),
                            )
                            .child(text("dBFS").font(theme.ui_font(10.0, 500.0)).color(theme.text_muted()))
                            .child(skinned_button(
                                "set/ceil-up1",
                                theme,
                                &s.assets,
                                ButtonLook::Edged,
                                None,
                                Some("+0.1"),
                                None,
                                24.0,
                                10.0,
                                false,
                                move |s| {
                                    let v = ((ceil_db + 0.1).clamp(
                                        app_config::AUDIO_DSP_OUTPUT_PROTECTION_CEILING_DBFS_MIN,
                                        app_config::AUDIO_DSP_OUTPUT_PROTECTION_CEILING_DBFS_MAX,
                                    ) * 10.0)
                                        .round()
                                        / 10.0;
                                    s.proto.set_app_setting(
                                        &mut s.client,
                                        app_config::AUDIO_DSP_OUTPUT_PROTECTION_CEILING_DBFS,
                                        json!(v),
                                    );
                                },
                            ))
                            .child(skinned_button(
                                "set/ceil-up5",
                                theme,
                                &s.assets,
                                ButtonLook::Edged,
                                None,
                                Some("+0.5"),
                                None,
                                24.0,
                                10.0,
                                false,
                                move |s| {
                                    let v = ((ceil_db + 0.5).clamp(
                                        app_config::AUDIO_DSP_OUTPUT_PROTECTION_CEILING_DBFS_MIN,
                                        app_config::AUDIO_DSP_OUTPUT_PROTECTION_CEILING_DBFS_MAX,
                                    ) * 10.0)
                                        .round()
                                        / 10.0;
                                    s.proto.set_app_setting(
                                        &mut s.client,
                                        app_config::AUDIO_DSP_OUTPUT_PROTECTION_CEILING_DBFS,
                                        json!(v),
                                    );
                                },
                            )),
                    )
                    .child(setting_toggle_row(
                        "set/lim",
                        tr("settings.outputLimiter"),
                        tr("settings.preventHarshDigitalClippingAt"),
                        limiter,
                        theme,
                        move |s| {
                            s.proto.set_app_setting(
                                &mut s.client,
                                app_config::AUDIO_DSP_OUTPUT_LIMITER_ENABLED,
                                json!(!limiter),
                            );
                        },
                    ))
                    .child({
                        let inst_val = if mono_full { tr("common.on") } else { tr("common.off") };
                        let mono_desc = format!(
                            "{} {}",
                            tr("settings.aCentredRigSits3"),
                            tr_args("settings.thisInstance", &[("instanceValue", &inst_val)])
                        );
                        setting_toggle_row(
                            "set/mono-full",
                            tr("settings.fullLevelOnMonoOutputs"),
                            &mono_desc,
                            mono_full,
                            theme,
                            move |s| {
                                s.proto.set_app_setting(
                                    &mut s.client,
                                    app_config::AUDIO_DSP_MONO_OUTPUT_UNITY,
                                    json!(!mono_full),
                                );
                            },
                        )
                    })
                    .child(setting_toggle_row(
                        "set/nam-cal",
                        tr("settings.namAutoInputCalibration"),
                        tr("settings.automaticallyAlignCalibratedNamCaptures"),
                        nam_cal,
                        theme,
                        move |s| {
                            s.proto.set_app_setting(
                                &mut s.client,
                                app_config::AUDIO_NAM_AUTO_INPUT_CALIBRATION,
                                json!(!nam_cal),
                            );
                        },
                    ))
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .gap(6.0)
                            .child(
                                col()
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .gap(2.0)
                                    .child(
                                        text(tr("settings.interfaceCalibrationLevel"))
                                            .font(theme.ui_font(12.0, 600.0))
                                            .color(theme.text()),
                                    )
                                    .child(
                                        text(tr("settings.referenceLevelOfYourAudio"))
                                            .font(theme.ui_font(10.0, 400.0))
                                            .color(theme.text_muted())
                                            .w_full()
                                            .wrap(),
                                    ),
                            )
                            .child(skinned_button(
                                "set/cal-dn",
                                theme,
                                &s.assets,
                                ButtonLook::Edged,
                                None,
                                Some("-0.5"),
                                None,
                                24.0,
                                10.0,
                                false,
                                move |s| {
                                    let v = (iface_dbu - 0.5).clamp(
                                        app_config::AUDIO_NAM_INTERFACE_CALIBRATION_LEVEL_DBU_MIN,
                                        app_config::AUDIO_NAM_INTERFACE_CALIBRATION_LEVEL_DBU_MAX,
                                    );
                                    s.proto.set_app_setting(
                                        &mut s.client,
                                        app_config::AUDIO_NAM_INTERFACE_CALIBRATION_LEVEL_DBU,
                                        json!(v),
                                    );
                                },
                            ))
                            .child(
                                row()
                                    .w(64.0)
                                    .h(24.0)
                                    .px(6.0)
                                    .center_y()
                                    .radius(5.0)
                                    .fill(theme.input())
                                    .border(1.0, theme.border())
                                    .child(
                                        text_input(&s.dsp_cal_edit, theme.ui_font(11.0, 600.0))
                                            .single_line()
                                            .label(tr("settings.interfaceCalibrationLevel"))
                                            .placeholder(format!("{iface_dbu:.1}"), theme.text())
                                            .color(theme.text())
                                            .grow(1.0)
                                            .min_w(0.0)
                                            .on_edit(|s: &mut AppState| &mut s.dsp_cal_edit)
                                            .on_submit(|s: &mut AppState, _tx| {
                                                if let Ok(raw) = s.dsp_cal_edit.text.trim().parse::<f64>()
                                                    && raw.is_finite()
                                                {
                                                    let v = (raw.clamp(
                                                        app_config::AUDIO_NAM_INTERFACE_CALIBRATION_LEVEL_DBU_MIN,
                                                        app_config::AUDIO_NAM_INTERFACE_CALIBRATION_LEVEL_DBU_MAX,
                                                    ) * 2.0)
                                                        .round()
                                                        / 2.0;
                                                    s.proto.set_app_setting(
                                                        &mut s.client,
                                                        app_config::AUDIO_NAM_INTERFACE_CALIBRATION_LEVEL_DBU,
                                                        json!(v),
                                                    );
                                                    s.dsp_cal_edit = crate::text_field::TextEdit::new("");
                                                }
                                            })
                                            .on_focus_lost(|s: &mut AppState, _tx| {
                                                if let Ok(raw) = s.dsp_cal_edit.text.trim().parse::<f64>()
                                                    && raw.is_finite()
                                                {
                                                    let v = (raw.clamp(
                                                        app_config::AUDIO_NAM_INTERFACE_CALIBRATION_LEVEL_DBU_MIN,
                                                        app_config::AUDIO_NAM_INTERFACE_CALIBRATION_LEVEL_DBU_MAX,
                                                    ) * 2.0)
                                                        .round()
                                                        / 2.0;
                                                    s.proto.set_app_setting(
                                                        &mut s.client,
                                                        app_config::AUDIO_NAM_INTERFACE_CALIBRATION_LEVEL_DBU,
                                                        json!(v),
                                                    );
                                                }

                                                s.dsp_cal_edit = crate::text_field::TextEdit::new("");
                                            }),
                                    ),
                            )
                            .child(text("dBu").font(theme.ui_font(10.0, 500.0)).color(theme.text_muted()))
                            .child(skinned_button(
                                "set/cal-up",
                                theme,
                                &s.assets,
                                ButtonLook::Edged,
                                None,
                                Some("+0.5"),
                                None,
                                24.0,
                                10.0,
                                false,
                                move |s| {
                                    let v = (iface_dbu + 0.5).clamp(
                                        app_config::AUDIO_NAM_INTERFACE_CALIBRATION_LEVEL_DBU_MIN,
                                        app_config::AUDIO_NAM_INTERFACE_CALIBRATION_LEVEL_DBU_MAX,
                                    );
                                    s.proto.set_app_setting(
                                        &mut s.client,
                                        app_config::AUDIO_NAM_INTERFACE_CALIBRATION_LEVEL_DBU,
                                        json!(v),
                                    );
                                },
                            )),
                    ),
            )
        }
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
                    tr("settings.iOLatencyCaps"),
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

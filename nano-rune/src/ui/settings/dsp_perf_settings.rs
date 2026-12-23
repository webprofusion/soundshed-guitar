//! The Processing and Levels & Switching tabs of DSP Performance (`settings-performance.html`).
use super::*;
use crate::text_field::TextEdit;

/// A number the user types or steps, stored as an app setting.
struct NumberSetting {
    id: &'static str,
    setting: &'static str,
    label: &'static str,
    hint: &'static str,
    unit: &'static str,
    min: f64,
    max: f64,
    /// How many steps make one: 10 for tenths.
    per_unit: f64,
    steps: &'static [f64],
    edit: fn(&mut AppState) -> &mut TextEdit,
}

impl NumberSetting {
    fn fit(&self, v: f64) -> f64 {
        (v.clamp(self.min, self.max) * self.per_unit).round() / self.per_unit
    }
}

fn store(s: &mut AppState, setting: &str, v: f64) {
    s.proto.set_app_setting(&mut s.client, setting, json!(v));
}

/// Stores what was typed; anything but a number leaves the setting as it was.
fn commit_typed(s: &mut AppState, spec: &NumberSetting) {
    let typed = (spec.edit)(s).text.trim().parse::<f64>();

    if let Ok(v) = typed
        && v.is_finite()
    {
        store(s, spec.setting, spec.fit(v));
    }

    *(spec.edit)(s) = TextEdit::new("");
}

fn number_setting(s: &AppState, theme: &Theme, spec: &'static NumberSetting, shown: &TextEdit, value: f64) -> El {
    let step = |d: f64| {
        skinned_button(
            &format!("set/{}/{d:+}", spec.id),
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(&format!("{d:+}")),
            None,
            26.0,
            10.0,
            false,
            move |s| {
                let v = s.client.ext.setting_f64(spec.setting, value);
                store(s, spec.setting, spec.fit(v + d));
            },
        )
    };
    let field = row()
        .w(76.0)
        .min_w(76.0)
        .h(28.0)
        .px(8.0)
        .center_y()
        .radius(6.0)
        .fill(theme.input())
        .border(1.0, theme.border())
        .child(
            text_input(shown, theme.ui_font(11.5, 600.0))
                .single_line()
                .label(tr(spec.label))
                .placeholder(format!("{value:.1}"), theme.text())
                .color(theme.text())
                .grow(1.0)
                .min_w(0.0)
                .on_edit(|s: &mut AppState| &mut *(spec.edit)(s))
                .on_submit(|s: &mut AppState, _tx| commit_typed(s, spec))
                .on_focus_lost(|s: &mut AppState, _tx| commit_typed(s, spec)),
        );
    let control = row()
        .gap(6.0)
        .center_y()
        .flex_wrap()
        .child(field)
        .child(
            text(spec.unit)
                .font(theme.ui_font(11.0, 400.0))
                .color(theme.text_secondary()),
        )
        .children(spec.steps.iter().map(|d| step(*d)));
    col()
        .w_full()
        .gap(6.0)
        .child(setting_row(tr(spec.label), theme, control))
        .children(setting_hint(tr(spec.hint), theme))
}

static CEILING: NumberSetting = NumberSetting {
    id: "ceil",
    setting: app_config::AUDIO_DSP_OUTPUT_PROTECTION_CEILING_DBFS,
    label: "settings.outputProtectionCeiling",
    hint: "settings.theLevelTheOutputLimiter",
    unit: "dBFS",
    min: app_config::AUDIO_DSP_OUTPUT_PROTECTION_CEILING_DBFS_MIN,
    max: app_config::AUDIO_DSP_OUTPUT_PROTECTION_CEILING_DBFS_MAX,
    per_unit: 10.0,
    steps: &[-0.5, -0.1, 0.1, 0.5],
    edit: |s| &mut s.dsp_ceiling_edit,
};

static CALIBRATION: NumberSetting = NumberSetting {
    id: "cal",
    setting: app_config::AUDIO_NAM_INTERFACE_CALIBRATION_LEVEL_DBU,
    label: "settings.interfaceCalibrationLevel",
    hint: "settings.referenceLevelOfYourAudio",
    unit: "dBu",
    min: app_config::AUDIO_NAM_INTERFACE_CALIBRATION_LEVEL_DBU_MIN,
    max: app_config::AUDIO_NAM_INTERFACE_CALIBRATION_LEVEL_DBU_MAX,
    per_unit: 2.0,
    steps: &[-0.5, 0.5],
    edit: |s| &mut s.dsp_cal_edit,
};

/// A menu that stores the number of the choice picked, with its hint under it.
fn choice_setting(
    s: &AppState,
    theme: &Theme,
    key: &str,
    setting: &'static str,
    labels: [&'static str; 2],
    options: Vec<String>,
    chosen: usize,
) -> El {
    let shown = options.get(chosen).cloned().unwrap_or_default();
    let items = options
        .iter()
        .enumerate()
        .map(|(i, l)| DropdownItem::new(l, i == chosen))
        .collect();
    let menu = dropdown(key, s, theme, &shown, None, 30.0, items, move |s, i| {
        s.proto.set_app_setting(&mut s.client, setting, json!(i));
    })
    .w(0.0)
    .grow(1.0)
    .min_w(0.0)
    .max_w(420.0);
    col()
        .w_full()
        .gap(6.0)
        .child(setting_row(tr(labels[0]), theme, menu))
        .children(setting_hint(tr(labels[1]), theme))
}

fn index_setting(s: &AppState, setting: &str, default: f64) -> usize {
    s.client.ext.setting_f64(setting, default).round().max(0.0) as usize
}

pub(super) fn build_processing_subtab(s: &AppState, theme: &Theme) -> El {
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
    let slim = s.client.ext.setting_f64(
        app_config::AUDIO_NAM_SLIMMABLE_SIZE,
        app_config::AUDIO_NAM_SLIMMABLE_SIZE_DEFAULT,
    );
    let processing = section_card(
        tr_upper("settings.processing"),
        theme,
        col()
            .w_full()
            .gap(6.0)
            .child(setting_toggle_row(
                "set/mc",
                tr("settings.useMultipleCpuCores"),
                tr("settings.spreadsHeavyChainsStereoNam"),
                multicore,
                theme,
                move |s| s.proto.set_app_setting(&mut s.client, mc_key, json!(!multicore)),
            ))
            .child(setting_toggle_row(
                "set/fast-nam",
                tr("settings.fastNamEngine"),
                tr("settings.runsNamAmpAndEffect"),
                fast_nam,
                theme,
                move |s| {
                    s.proto
                        .set_app_setting(&mut s.client, app_config::AUDIO_NAM_FUSED_ENGINE, json!(!fast_nam))
                },
            )),
    );
    let end = |t: &'static str| {
        text(t.to_uppercase())
            .font(theme.ui_font(10.5, 500.0))
            .color(theme.text_secondary())
    };
    let slider_w = if s.is_narrow() { 150.0 } else { 280.0 };
    let quality = row()
        .gap(10.0)
        .center_y()
        .flex_wrap()
        .child(end(tr("common.min")))
        .child(h_slider(
            "set/slim-slider",
            theme,
            slider_w,
            slim.clamp(0.0, 1.0) as f32,
            1.0,
            |s, n| {
                let v = ((n as f64) * 100.0).round() / 100.0;
                s.proto
                    .set_app_setting(&mut s.client, app_config::AUDIO_NAM_SLIMMABLE_SIZE, json!(v));
            },
        ))
        .child(end(tr("common.max")))
        .child(
            text(format!("{:.0}%", slim * 100.0))
                .font(theme.ui_font(11.0, 600.0))
                .color(theme.text())
                .w(38.0),
        );
    let oversampling = std::iter::once(tr("common.off").to_string())
        .chain(["2x", "4x", "8x", "16x", "32x"].map(String::from))
        .collect();
    let filters = ["settings.minimumPhase", "settings.linearShort", "settings.linearLong"]
        .map(|k| tr(k).to_string())
        .to_vec();
    let nam = section_card(
        tr_upper("settings.namProcessingQuality"),
        theme,
        col()
            .w_full()
            .gap(6.0)
            .child(setting_label(tr("settings.adjustQuality"), theme))
            .child(quality)
            .children(setting_hint(tr("settings.adjustQualityWhileWatchingDsp"), theme))
            .child(choice_setting(
                s,
                theme,
                "set/os-dd",
                app_config::AUDIO_NAM_OVERSAMPLING,
                ["settings.oversampling", "settings.rendersNamModelsAtA"],
                oversampling,
                index_setting(
                    s,
                    app_config::AUDIO_NAM_OVERSAMPLING,
                    app_config::AUDIO_NAM_OVERSAMPLING_DEFAULT as f64,
                ),
            ))
            .child(choice_setting(
                s,
                theme,
                "set/aa-dd",
                app_config::AUDIO_NAM_ANTI_ALIAS_PHASE,
                ["settings.aaFilter", "settings.antiAliasFilterForThe"],
                filters,
                index_setting(
                    s,
                    app_config::AUDIO_NAM_ANTI_ALIAS_PHASE,
                    app_config::AUDIO_NAM_ANTI_ALIAS_PHASE_DEFAULT as f64,
                ),
            )),
    );
    col().w_full().gap(12.0).child(processing).child(nam)
}

/// What this plugin instance runs, beside the setting that only new instances take. Nothing in the
/// standalone, which takes the setting at once, or until the engine has said.
fn mono_instance_note(standalone: bool, instance: Option<bool>, setting: bool) -> String {
    let Some(own) = instance.filter(|_| !standalone) else {
        return String::new();
    };
    let value = tr(if own { "common.on" } else { "common.off" }).to_lowercase();
    let key = if own == setting {
        "settings.thisInstance"
    } else {
        "settings.thisInstanceKeepsItsOwnValue"
    };
    tr_args(key, &[("instanceValue", &value)])
}

pub(super) fn build_levels_subtab(s: &AppState, theme: &Theme) -> El {
    let ext = &s.client.ext;
    let limiter = ext.setting_bool(
        app_config::AUDIO_DSP_OUTPUT_LIMITER_ENABLED,
        app_config::AUDIO_DSP_OUTPUT_LIMITER_ENABLED_DEFAULT,
    );
    let mono_full = ext.setting_bool(
        app_config::AUDIO_DSP_MONO_OUTPUT_UNITY,
        app_config::AUDIO_DSP_MONO_OUTPUT_UNITY_DEFAULT,
    );
    let nam_cal = ext.setting_bool(
        app_config::AUDIO_NAM_AUTO_INPUT_CALIBRATION,
        app_config::AUDIO_NAM_AUTO_INPUT_CALIBRATION_DEFAULT,
    );
    let tails = (0..=app_config::AUDIO_PRESET_SWITCH_TAIL_BARS_MAX)
        .map(|b| {
            if b == 0 {
                tr("common.off").to_string()
            } else {
                tr_args("looper.bars", &[("count", &b)])
            }
        })
        .collect();
    let switching = section_card(
        tr_upper("settings.presetSwitching"),
        theme,
        choice_setting(
            s,
            theme,
            "set/tail-dd",
            app_config::AUDIO_PRESET_SWITCH_TAIL_BARS,
            ["settings.carryDelayReverbTails", "settings.letsThePresetYouJust"],
            tails,
            index_setting(
                s,
                app_config::AUDIO_PRESET_SWITCH_TAIL_BARS,
                app_config::AUDIO_PRESET_SWITCH_TAIL_BARS_DEFAULT as f64,
            ),
        ),
    );
    let mono_hint = format!(
        "{} {}",
        tr("settings.aCentredRigSits3"),
        mono_instance_note(ext.environment.standalone, ext.mixer.mono_output_unity, mono_full)
    );
    let levels = section_card(
        tr_upper("settings.advancedDspLevelTargets"),
        theme,
        col()
            .w_full()
            .gap(6.0)
            .children(setting_hint(tr("settings.targetLevelWhenAutoLevelling"), theme))
            .child(number_setting(
                s,
                theme,
                &CEILING,
                &s.dsp_ceiling_edit,
                ext.setting_f64(
                    CEILING.setting,
                    app_config::AUDIO_DSP_OUTPUT_PROTECTION_CEILING_DBFS_DEFAULT,
                ),
            ))
            .child(setting_toggle_row(
                "set/lim",
                tr("settings.outputLimiter"),
                tr("settings.catchesPeaksAtTheVery"),
                limiter,
                theme,
                move |s| {
                    s.proto.set_app_setting(
                        &mut s.client,
                        app_config::AUDIO_DSP_OUTPUT_LIMITER_ENABLED,
                        json!(!limiter),
                    )
                },
            ))
            .child(setting_toggle_row(
                "set/mono-full",
                tr("settings.fullLevelOnMonoOutputs"),
                mono_hint.trim(),
                mono_full,
                theme,
                move |s| {
                    s.proto.set_app_setting(
                        &mut s.client,
                        app_config::AUDIO_DSP_MONO_OUTPUT_UNITY,
                        json!(!mono_full),
                    )
                },
            ))
            .child(setting_toggle_row(
                "set/nam-cal",
                tr("settings.namAutoInputCalibration"),
                tr("settings.automaticallyCorrectNamInputLevel"),
                nam_cal,
                theme,
                move |s| {
                    s.proto.set_app_setting(
                        &mut s.client,
                        app_config::AUDIO_NAM_AUTO_INPUT_CALIBRATION,
                        json!(!nam_cal),
                    )
                },
            ))
            .child(number_setting(
                s,
                theme,
                &CALIBRATION,
                &s.dsp_cal_edit,
                ext.setting_f64(
                    CALIBRATION.setting,
                    app_config::AUDIO_NAM_INTERFACE_CALIBRATION_LEVEL_DBU_DEFAULT,
                ),
            )),
    );
    col().w_full().gap(12.0).child(switching).child(levels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_instance_note_is_the_instances_own() {
        assert_eq!(mono_instance_note(true, Some(true), false), "");
        assert_eq!(mono_instance_note(false, None, true), "");
        let same = mono_instance_note(false, Some(true), true);
        let own = mono_instance_note(false, Some(false), true);
        assert!(same.contains("on") && own.contains("off"));
        assert_ne!(same, mono_instance_note(false, Some(true), false));
    }

    #[test]
    fn typed_numbers_stay_in_range_and_on_a_step() {
        assert_eq!(CEILING.fit(-0.26), -0.3);
        assert_eq!(CEILING.fit(4.0), CEILING.max);
        assert_eq!(CALIBRATION.fit(12.3), 12.5);
    }
}

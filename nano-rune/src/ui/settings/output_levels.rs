//! The output's and the model calibration's cards of Audio & MIDI (`settings-audio-midi.html`).
use super::dsp_perf_settings::{NumberSetting, number_setting};
use super::*;

static CEILING: NumberSetting = NumberSetting {
    id: "ceil",
    store: |s, v| {
        let setting = app_config::AUDIO_DSP_OUTPUT_PROTECTION_CEILING_DBFS;
        s.proto.set_app_setting(&mut s.client, setting, json!(v));
    },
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
    store: |s, v| {
        let setting = app_config::AUDIO_NAM_INTERFACE_CALIBRATION_LEVEL_DBU;
        s.proto.set_app_setting(&mut s.client, setting, json!(v));
    },
    label: "settings.interfaceCalibrationLevel",
    hint: "settings.referenceLevelOfYourAudio",
    unit: "dBu",
    min: app_config::AUDIO_NAM_INTERFACE_CALIBRATION_LEVEL_DBU_MIN,
    max: app_config::AUDIO_NAM_INTERFACE_CALIBRATION_LEVEL_DBU_MAX,
    per_unit: 2.0,
    steps: &[-0.5, 0.5],
    edit: |s| &mut s.dsp_cal_edit,
};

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

pub(super) fn build_output_card(s: &AppState, theme: &Theme) -> El {
    let ext = &s.client.ext;
    let limiter = ext.setting_bool(
        app_config::AUDIO_DSP_OUTPUT_LIMITER_ENABLED,
        app_config::AUDIO_DSP_OUTPUT_LIMITER_ENABLED_DEFAULT,
    );
    let mono_full = ext.setting_bool(
        app_config::AUDIO_DSP_MONO_OUTPUT_UNITY,
        app_config::AUDIO_DSP_MONO_OUTPUT_UNITY_DEFAULT,
    );
    let mono_hint = format!(
        "{} {}",
        tr("settings.aCentredRigSits3"),
        mono_instance_note(ext.environment.standalone, ext.mixer.mono_output_unity, mono_full)
    );
    section_card(
        tr_upper("common.output"),
        theme,
        col()
            .w_full()
            .gap(6.0)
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
            .child(number_setting(
                s,
                theme,
                &CEILING,
                &s.dsp_ceiling_edit,
                ext.setting_f64(
                    app_config::AUDIO_DSP_OUTPUT_PROTECTION_CEILING_DBFS,
                    app_config::AUDIO_DSP_OUTPUT_PROTECTION_CEILING_DBFS_DEFAULT,
                ),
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
            )),
    )
}

pub(super) fn build_calibration_card(s: &AppState, theme: &Theme) -> El {
    let ext = &s.client.ext;
    let nam_cal = ext.setting_bool(
        app_config::AUDIO_NAM_AUTO_INPUT_CALIBRATION,
        app_config::AUDIO_NAM_AUTO_INPUT_CALIBRATION_DEFAULT,
    );
    section_card(
        tr_upper("settings.namCalibration"),
        theme,
        col()
            .w_full()
            .gap(6.0)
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
                    app_config::AUDIO_NAM_INTERFACE_CALIBRATION_LEVEL_DBU,
                    app_config::AUDIO_NAM_INTERFACE_CALIBRATION_LEVEL_DBU_DEFAULT,
                ),
            )),
    )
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

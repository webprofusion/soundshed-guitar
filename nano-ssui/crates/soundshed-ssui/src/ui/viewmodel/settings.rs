//! ViewModel structs & builders for Settings (General, Audio & MIDI, DSP, UI, Collections, Help) and Designers.

use super::SimpleItemVm;
use crate::app_state::AppState;
use crate::model_ext::audio_device_alert_for;

#[derive(Clone, Debug, Default)]
pub struct SettingsVm {
    pub activeTab: i64,
    pub dspSubTab: i64,
    pub appVersion: String,
    pub profilePath: String,
    pub checkUpdatesOnStart: bool,
    pub updateStatusText: String,
    pub t3kConnected: bool,
    pub hasAudioAlert: bool,
    pub audioAlertMessage: String,
    pub audioAlertActionLabel: String,
    pub isStandaloneAudio: bool,
    pub muteDirectInput: bool,
    pub hasDriverControlPanel: bool,
    pub midiDevices: Vec<SimpleItemVm>,
    pub audioBackendLabel: String,
    pub audioOutputLabel: String,
    pub audioInputLabel: String,
    pub sampleRateLabel: String,
    pub bufferSizeLabel: String,
    pub signalTestRunning: bool,
    pub dspLoadPctText: String,
    pub dspBudgetText: String,
    pub dspNodes: Vec<DspNodeRowVm>,
    pub outputLimiter: bool,
    pub presetSpillover: bool,
    pub namOversampling: String,
    pub namQuality: String,
    pub presetTailBars: i64,
    pub touchControls: bool,
    pub useRuneEditor: bool,
    pub featureFlags: Vec<FeatureFlagVm>,
}

#[derive(Clone, Debug, Default)]
pub struct DspNodeRowVm {
    pub name: String,
    pub cpuText: String,
    pub latencyText: String,
    pub levelText: String,
}

#[derive(Clone, Debug, Default)]
pub struct FeatureFlagVm {
    pub key: String,
    pub name: String,
    pub description: String,
    pub enabled: bool,
}


#[derive(Clone, Debug, Default)]
pub struct DesignersVm {
    pub blendName: String,
    pub compositeName: String,
    pub layoutName: String,
    pub layoutSnapGrid: bool,
    pub wasmName: String,
}


pub(super) fn build_settings_vm(s: &AppState) -> SettingsVm {
    let dp = &s.client.ext.dsp_perf;
    let sr = dp.sample_rate.max(48000.0);
    let budget_us = dp.real_time_us.max(1.0);
    let dsp_nodes = s
        .client
        .active_preset
        .as_ref()
        .map(|p| {
            p.graph
                .nodes
                .iter()
                .map(|n| {
                    let us = dp.node_times_us.get(&n.id).copied().unwrap_or(0.0);
                    let lat_s = dp.node_latency_samples.get(&n.id).copied().unwrap_or(0);
                    let peak = s
                        .client
                        .telemetry
                        .nodes
                        .get(&n.id)
                        .map(|r| r.peak_db)
                        .unwrap_or(-120.0);
                    DspNodeRowVm {
                        name: s.client.node_display_name(n),
                        cpuText: format!("{:.1}%", (us / budget_us) * 100.0),
                        latencyText: format!("{:.1} ms", (lat_s as f64 / sr) * 1000.0),
                        levelText: format!("{:.1} dB", peak),
                    }
                })
                .collect()
        })
        .unwrap_or_default();

    let flags_spec: &[(&str, &str, &str)] = &[
        ("jamExperience", "Jam Experience", "Show Jam tab (Backing Tracks, Scale Guide, Riffs, Practice Tool)"),
        ("looper", "Live Looper", "Enable docked multi-layer audio looper"),
        ("riffLibrary", "Riff Library", "Enable instant riff capture and playback"),
        ("toneSharing", "Community Tone Sharing", "Browse and share community presets and packs"),
        ("tone3000", "TONE3000 Integration", "Discover and download NAM models and IRs"),
        ("factoryPresetPacks", "Factory Preset Packs", "Include built-in factory presets in browsers"),
        ("effectsPerformancePads", "Effects Performance Pads", "Allow toggling individual effects on stage pads"),
    ];
    let feature_flags = flags_spec
        .iter()
        .map(|(k, name, desc)| FeatureFlagVm {
            key: (*k).into(),
            name: (*name).into(),
            description: (*desc).into(),
            enabled: s.client.ext.feature_enabled(k),
        })
        .collect();

    let ad = &s.client.ext.audio_device;
    let locale = s
        .client
        .ext
        .app_settings
        .get("ui.locale")
        .and_then(|v| v.as_str())
        .unwrap_or("en");
    let alert = if ad.known {
        audio_device_alert_for(locale, ad, "")
    } else {
        None
    };
    let (has_alert, alert_msg, alert_act_lbl) = match alert {
        Some((msg, act)) => (true, msg, act.map(|(l, _)| l.to_string()).unwrap_or_default()),
        None => (false, String::new(), String::new()),
    };
    let midi_devices: Vec<SimpleItemVm> = ad
        .midi_inputs
        .iter()
        .map(|mi| SimpleItemVm {
            id: mi.identifier.clone(),
            name: mi.name.clone(),
            detail: "MIDI Input".into(),
            active: mi.enabled,
            badge: String::new(),
        })
        .collect();
    SettingsVm {
        activeTab: s.settings_tab as i64,
        dspSubTab: s.settings_perf_subtab as i64,
        appVersion: if s.client.ext.app_info.version.is_empty() {
            "Dev Build".into()
        } else {
            s.client.ext.app_info.version.clone()
        },
        profilePath: s
            .client
            .ext
            .app_settings
            .get("app.dataDirectory")
            .and_then(|v| v.as_str())
            .unwrap_or("Soundshed Guitar Profile")
            .to_string(),
        checkUpdatesOnStart: s.client.ext.setting_bool("app.checkForUpdatesOnStartup", true),
        updateStatusText: if s.client.ext.app_info.update_available_version.is_empty() {
            "Up to date".into()
        } else {
            format!("Update v{} available", s.client.ext.app_info.update_available_version)
        },
        t3kConnected: s.client.ext.t3k_oauth.status == "connected",
        hasAudioAlert: has_alert,
        audioAlertMessage: alert_msg,
        audioAlertActionLabel: alert_act_lbl,
        isStandaloneAudio: ad.known || !ad.device_types.is_empty(),
        muteDirectInput: ad.input_muted,
        hasDriverControlPanel: ad.has_control_panel,
        midiDevices: midi_devices,
        audioBackendLabel: if ad.device_type.is_empty() { "Default".into() } else { ad.device_type.clone() },
        audioOutputLabel: if ad.output_device.is_empty() { "System Output".into() } else { ad.output_device.clone() },
        audioInputLabel: if ad.input_device.is_empty() { "System Input".into() } else { ad.input_device.clone() },
        sampleRateLabel: format!("{:.0} Hz", ad.sample_rate.max(48000.0)),
        bufferSizeLabel: format!("{} samples", ad.buffer_size.max(64)),
        signalTestRunning: !s.client.ext.signal_test_result.is_empty(),
        dspLoadPctText: format!("{:.1}%", dp.dsp_load_percent),
        dspBudgetText: format!("{:.2} / {:.2} ms", dp.total_processing_us / 1000.0, dp.real_time_us / 1000.0),
        dspNodes: dsp_nodes,
        outputLimiter: s.client.ext.setting_bool("audio.dsp.outputLimiterEnabled", true),
        presetSpillover: s.client.ext.setting_bool("audio.presetSpillover", true),
        namOversampling: s
            .client
            .ext
            .app_settings
            .get("audio.nam.oversampling")
            .and_then(|v| v.as_str())
            .unwrap_or("auto")
            .to_string(),
        namQuality: s
            .client
            .ext
            .app_settings
            .get("audio.nam.slimmableSize")
            .and_then(|v| v.as_str())
            .unwrap_or("full")
            .to_string(),
        presetTailBars: s
            .client
            .ext
            .app_settings
            .get("audio.presetSwitch.tailBars")
            .and_then(|v| v.as_i64())
            .unwrap_or(2),
        touchControls: s.client.ext.setting_bool("ui.touchControls", false),
        useRuneEditor: s.client.ext.setting_bool("ui.runeNativeEditor", false),
        featureFlags: feature_flags,
    }
}

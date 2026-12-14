//! ViewModel structs & builders for global chrome: Control Bar, Global EQ, Footer, and Preset Chooser.

use super::{ModeOptionVm, SimpleItemVm};
use crate::app_state::{AppState, PresetFilter};
use std::collections::HashSet;

#[derive(Clone, Debug, Default)]
pub struct ControlBarVm {
    pub collapsed: bool,
    pub labelled: bool,
    pub inputPeakDb: f64,
    pub inputClipped: bool,
    pub outputPeakDb: f64,
    pub outputClipped: bool,
    pub inputGainNorm: f64,
    pub inputGainText: String,
    pub inputGainRaw: String,
    pub hasActiveLevelling: bool,
    pub levellingTab: i64,
    pub trainActive: bool,
    pub trainPeakText: String,
    pub inputModeIcon: String,
    pub inputModeLabel: String,
    pub inputModeWarn: bool,
    pub otherInputHintText: String,
    pub gateEnabled: bool,
    pub gateModeIndex: i64,
    pub gateThresholdNorm: f64,
    pub gateThresholdText: String,
    pub gateThresholdRaw: String,
    pub gateAttackNorm: f64,
    pub gateAttackText: String,
    pub gateHoldNorm: f64,
    pub gateHoldText: String,
    pub gateReleaseNorm: f64,
    pub gateReleaseText: String,
    pub gateSwellNorm: f64,
    pub gateSwellText: String,
    pub gateLearning: bool,
    pub gateLearnStatus: String,
    pub transposeEnabled: bool,
    pub transposeSemitones: i64,
    pub transposeText: String,
    pub transposeNorm: f64,
    pub masterGainNorm: f64,
    pub masterGainText: String,
    pub masterGainRaw: String,
    pub globalEqEnabled: bool,
    pub outputMuted: bool,
    pub dspLoadPct: f64,
    pub dspLoadText: String,
    pub latencyMsText: String,
    pub sampleRateText: String,
    pub bufferSizeText: String,
    pub tileShowCpu: bool,
    pub tileShowLatency: bool,
    pub tileShowSr: bool,
    pub presetName: String,
    pub presetCategory: String,
    pub presetDirty: bool,
    pub presetFavorite: bool,
    pub presetIsFactory: bool,
    pub canModifyPreset: bool,
    pub canBack: bool,
    pub canFwd: bool,
    pub saveModalIsSaveAs: bool,
    pub saveModalTab: i64,
    pub saveFolderLabel: String,
    pub designedPeakText: String,
    pub presetDetailsName: String,
    pub presetDetailsAuthor: String,
    pub presetDetailsCategory: String,
    pub presetDetailsDesc: String,
    pub presetDetailsTags: String,
    pub presetDetailsMissingCount: i64,
    pub presetDetailsBlockCount: i64,
    pub presetDetailsBlocks: Vec<SimpleItemVm>,
    pub levellingProfiles: Vec<SimpleItemVm>,
    pub inputModeOptions: Vec<ModeOptionVm>,
    pub globalEqBands: Vec<EqBandVm>,
}


#[derive(Clone, Debug, Default)]
pub struct EqBandVm {
    pub idx: i64,
    pub label: String,
    pub hasShape: bool,
    pub shapeLabel: String,
    pub freqText: String,
    pub gainText: String,
    pub qText: String,
    pub gainNorm: f64,
    pub freqNorm: f64,
    pub qNorm: f64,
}

#[derive(Clone, Debug, Default)]
pub struct FooterVm {
    pub canUndo: bool,
    pub canRedo: bool,
    pub slotB: bool,
    pub clipName: String,
    pub demoPlaying: bool,
    pub demoRepeat: bool,
    pub demoSampleRateLabel: String,
    pub bpm: f64,
    pub bpmText: String,
    pub bpmShort: String,
    pub metronomeOn: bool,
    pub looperOpen: bool,
    pub chainWrap: bool,
    pub demoClips: Vec<SimpleItemVm>,
}

#[derive(Clone, Debug, Default)]
pub struct PresetChooserVm {
    pub activeTab: i64,
    pub sortLabel: String,
    pub filter: String,
    pub totalCount: i64,
    pub folders: Vec<FolderRowVm>,
    pub items: Vec<PresetRowVm>,
}

#[derive(Clone, Debug, Default)]
pub struct FolderRowVm {
    pub id: String,
    pub name: String,
    pub count: i64,
    pub depth: i64,
    pub active: bool,
}

#[derive(Clone, Debug, Default)]
pub struct PresetRowVm {
    pub id: String,
    pub name: String,
    pub category: String,
    pub isFactory: bool,
    pub isActive: bool,
    pub isFavorite: bool,
    pub rating: i64,
    pub ratingText: String,
}


pub(super) fn build_control_bar_vm(s: &AppState) -> ControlBarVm {
    let gc = &s.client.global_chain;
    let im = &s.client.ext.input_mode;
    let disp_mode = if im.host_controlled && im.mode != "dualMono" {
        "stereo"
    } else {
        im.mode.as_str()
    };
    let (mode_icon, mode_label) = match disp_mode {
        "monoLeft" => ("ui-im-mono1", "L"),
        "monoRight" => ("ui-im-mono2", "R"),
        "sum" => ("ui-im-monoSum", "L+R"),
        "dualMono" => ("ui-im-dualMono", "L/R"),
        "stereo" => ("ui-im-stereo", "ST"),
        _ => ("ui-im-mono", "AUTO"),
    };
    let preset_name = s
        .client
        .active_preset
        .as_ref()
        .map(|p| p.name.clone())
        .unwrap_or_else(|| "Untitled Preset".into());
    let preset_cat = s
        .client
        .active_preset
        .as_ref()
        .map(|p| p.category.clone())
        .unwrap_or_default();
    let is_factory = s
        .client
        .find_preset_summary(&s.client.active_preset_id)
        .is_some_and(|p| p.source == "factory");
    let is_fav = s.client.favorite_preset_ids.contains(&s.client.active_preset_id);
    let dsp_load = s.client.ext.dsp_perf.dsp_load_percent;
    let sr = s.client.ext.dsp_perf.sample_rate.max(48000.0);
    let lat_ms = (s.client.ext.dsp_perf.total_latency_samples as f64 / sr) * 1000.0;

    let details_summary = s
        .preset_details_id
        .as_deref()
        .and_then(|id| s.client.find_preset_summary(id));

    let mode_opts = [
        ("auto", "ui-im-mono", "Auto", "Follows active input channel automatically"),
        ("monoLeft", "ui-im-mono1", "Mono L", "Use Left / Channel 1 guitar input"),
        ("monoRight", "ui-im-mono2", "Mono R", "Use Right / Channel 2 guitar input"),
        ("stereo", "ui-im-stereo", "Stereo", "Process Left & Right independently"),
        ("sum", "ui-im-monoSum", "Sum L+R", "Sum both inputs to mono"),
    ]
    .into_iter()
    .map(|(id, ic, lbl, desc)| ModeOptionVm {
        id: id.into(),
        icon: ic.into(),
        label: lbl.into(),
        description: desc.into(),
        active: im.mode == id,
    })
    .collect();

    let levelling_profiles = s
        .client
        .ext
        .input_levelling
        .profiles
        .iter()
        .map(|p| SimpleItemVm {
            id: p.id.clone(),
            name: p.name.clone(),
            detail: format!("{:+.1} dB", p.trim_db),
            active: s.client.ext.input_levelling.active_id == p.id,
            badge: String::new(),
        })
        .collect();

    let band_names = ["Low", "Low Mid", "High Mid", "High"];
    let eq_bands = gc
        .eq_bands
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let has_shape = i == 0 || i == 3;
            let shape_val = if i == 0 { gc.eq_low_shape } else { gc.eq_high_shape };
            EqBandVm {
                idx: i as i64,
                label: band_names.get(i).copied().unwrap_or("Band").to_string(),
                hasShape: has_shape,
                shapeLabel: if shape_val == 1 { "Bell".into() } else { "Shelf".into() },
                freqText: if b.freq_hz >= 1000.0 {
                    format!("{:.1} kHz", b.freq_hz / 1000.0)
                } else {
                    format!("{:.0} Hz", b.freq_hz)
                },
                gainText: format!("{:+.1} dB", b.gain_db),
                qText: format!("{:.2}", b.q),
                gainNorm: ((b.gain_db + 12.0) / 24.0).clamp(0.0, 1.0),
                freqNorm: ((b.freq_hz.clamp(20.0, 20000.0).ln() - 20.0_f64.ln())
                    / (20000.0_f64.ln() - 20.0_f64.ln()))
                .clamp(0.0, 1.0),
                qNorm: ((b.q.clamp(0.3, 10.0) - 0.3) / 9.7).clamp(0.0, 1.0),
            }
        })
        .collect();

    let ad = &s.client.ext.audio_device;
    let il = &s.client.ext.input_levelling;
    let save_folder_label = if s.save_preset_folder_id.is_empty() {
        "Root".into()
    } else {
        s.client
            .ext
            .preset_folders
            .iter()
            .find(|f| f.id == s.save_preset_folder_id)
            .map(|f| f.name.clone())
            .unwrap_or_else(|| "Root".into())
    };
    let details_blocks: Vec<SimpleItemVm> = s
        .client
        .active_preset
        .as_ref()
        .map(|p| {
            p.graph
                .nodes
                .iter()
                .filter(|n| n.id != crate::model::INPUT_NODE_ID && n.id != crate::model::OUTPUT_NODE_ID)
                .map(|n| SimpleItemVm {
                    id: n.id.clone(),
                    name: s.client.node_display_name(n),
                    detail: if n.enabled { "Active".into() } else { "Bypassed".into() },
                    active: n.enabled,
                    badge: String::new(),
                })
                .collect()
        })
        .unwrap_or_default();

    ControlBarVm {
        collapsed: s.controls_collapsed,
        labelled: s.viewport[0] > 1280.0,
        inputPeakDb: s.client.telemetry.input.peak_db,
        inputClipped: s.client.telemetry.input.clipped,
        outputPeakDb: s.client.telemetry.output.peak_db,
        outputClipped: s.client.telemetry.output.clipped,
        inputGainNorm: ((gc.input_gain_db + 12.0) / 24.0).clamp(0.0, 1.0),
        inputGainText: format!("{:+.1} dB", gc.input_gain_db),
        inputGainRaw: format!("{:.1}", gc.input_gain_db),
        hasActiveLevelling: !il.active_id.is_empty(),
        levellingTab: s.input_levelling_tab as i64,
        trainActive: il.training_active,
        trainPeakText: if il.live_peak_dbfs > -100.0 {
            format!("{:.1} dBFS", il.live_peak_dbfs)
        } else {
            "-- dBFS".into()
        },
        inputModeIcon: mode_icon.into(),
        inputModeLabel: mode_label.into(),
        inputModeWarn: im.dual_mono_shared > 0,
        otherInputHintText: s
            .client
            .ext
            .other_input_hint
            .suggested_mode
            .as_deref()
            .map(|m| format!("Signal detected on other input — switch to {m}?"))
            .unwrap_or_default(),
        gateEnabled: gc.gate_enabled,
        gateModeIndex: s.gate_mode_idx as i64,
        gateThresholdNorm: ((gc.gate_threshold_db + 80.0) / 80.0).clamp(0.0, 1.0),
        gateThresholdText: format!("{:.0} dB", gc.gate_threshold_db),
        gateThresholdRaw: format!("{:.0}", gc.gate_threshold_db),
        gateAttackNorm: ((gc.gate_attack_ms - 0.1) / 49.9).clamp(0.0, 1.0),
        gateAttackText: format!("{:.1} ms", gc.gate_attack_ms),
        gateHoldNorm: (gc.gate_hold_ms / 500.0).clamp(0.0, 1.0),
        gateHoldText: format!("{:.0} ms", gc.gate_hold_ms),
        gateReleaseNorm: ((gc.gate_release_ms - 10.0) / 990.0).clamp(0.0, 1.0),
        gateReleaseText: format!("{:.0} ms", gc.gate_release_ms),
        gateSwellNorm: ((s.gate_swell_ms - 10.0) / 990.0).clamp(0.0, 1.0),
        gateSwellText: format!("{:.0} ms", s.gate_swell_ms),
        gateLearning: s.client.ext.gate_learn.state == "listening",
        gateLearnStatus: s.client.ext.gate_learn.reason.clone(),
        transposeEnabled: gc.transpose_semitones.abs() > 0.05,
        transposeSemitones: gc.transpose_semitones.round() as i64,
        transposeText: format!("{:+.0} st", gc.transpose_semitones),
        transposeNorm: ((gc.transpose_semitones + 12.0) / 24.0).clamp(0.0, 1.0),
        masterGainNorm: ((gc.output_gain_db + 24.0) / 36.0).clamp(0.0, 1.0),
        masterGainText: format!("{:+.1} dB", gc.output_gain_db),
        masterGainRaw: format!("{:.1}", gc.output_gain_db),
        globalEqEnabled: gc.eq_enabled,
        outputMuted: s.client.output_muted,
        dspLoadPct: dsp_load,
        dspLoadText: format!("{dsp_load:.1}%"),
        latencyMsText: format!("{lat_ms:.1} ms"),
        sampleRateText: format!("{:.1} kHz", sr / 1000.0),
        bufferSizeText: format!("{} smp", ad.buffer_size.max(64)),
        tileShowCpu: s.client.ext.setting_bool("ui.statusTileCpu", true),
        tileShowLatency: s.client.ext.setting_bool("ui.statusTileLatency", true),
        tileShowSr: s.client.ext.setting_bool("ui.statusTileSr", true),
        presetName: preset_name,
        presetCategory: preset_cat,
        presetDirty: s.client.active_preset_dirty,
        presetFavorite: is_fav,
        presetIsFactory: is_factory,
        canModifyPreset: s.client.active_preset.is_some(),
        canBack: s.client.preset_trail_pos > 0,
        canFwd: s.client.preset_trail_pos + 1 < s.client.preset_trail.len(),
        saveModalIsSaveAs: s.save_preset_as_mode,
        saveModalTab: s.save_preset_tab as i64,
        saveFolderLabel: save_folder_label,
        designedPeakText: s
            .save_preset_designed_peak
            .map(|p| format!("{p:+.1} dBFS"))
            .unwrap_or_else(|| "Auto (-12.0 dBFS)".into()),
        presetDetailsName: details_summary.map(|p| p.name.clone()).unwrap_or_default(),
        presetDetailsAuthor: details_summary.map(|p| p.source.clone()).unwrap_or_default(),
        presetDetailsCategory: details_summary.map(|p| p.category.clone()).unwrap_or_default(),
        presetDetailsDesc: details_summary.map(|p| p.description.clone()).unwrap_or_default(),
        presetDetailsTags: details_summary.map(|p| p.tags.join(", ")).unwrap_or_default(),
        presetDetailsMissingCount: s.client.missing_node_resources.len() as i64,
        presetDetailsBlockCount: details_blocks.len() as i64,
        presetDetailsBlocks: details_blocks,
        levellingProfiles: levelling_profiles,
        inputModeOptions: mode_opts,
        globalEqBands: eq_bands,
    }
}

pub(super) fn build_footer_vm(s: &AppState) -> FooterVm {
    let clip_name = if let Some(tid) = s.client.active_demo_clip_id.strip_prefix("riff:") {
        s.client
            .ext
            .riffs
            .riffs
            .iter()
            .find(|r| r.take_id == tid)
            .map(|r| format!("★ {}", r.title))
            .unwrap_or_else(|| "★ Riff".into())
    } else {
        s.client
            .demo_clips
            .iter()
            .find(|c| c.id == s.client.active_demo_clip_id)
            .map(|c| c.name.clone())
            .unwrap_or_else(|| "Guitar Riff 01".into())
    };
    let rates: [(u32, &str); 7] = [
        (0, "Auto"),
        (44100, "44.1 kHz"),
        (48000, "48 kHz"),
        (88200, "88.2 kHz"),
        (96000, "96 kHz"),
        (176400, "176.4 kHz"),
        (192000, "192 kHz"),
    ];
    let sr_lbl = rates
        .iter()
        .find(|(r, _)| s.client.demo_render_sample_rate as u32 == *r)
        .map(|(_, l)| (*l).to_string())
        .unwrap_or_else(|| "Auto".into());

    let demo_clips = s
        .client
        .demo_clips
        .iter()
        .map(|c| SimpleItemVm {
            id: c.id.clone(),
            name: c.name.clone(),
            detail: String::new(),
            active: s.client.active_demo_clip_id == c.id,
            badge: String::new(),
        })
        .collect();

    let bpm = s.client.ext.metronome.bpm;
    FooterVm {
        canUndo: !s.client.chain_history.undo_stack.is_empty(),
        canRedo: !s.client.chain_history.redo_stack.is_empty(),
        slotB: s.client.chain_history.active_slot_b,
        clipName: clip_name,
        demoPlaying: s.client.demo_playing,
        demoRepeat: s.client.demo_repeat,
        demoSampleRateLabel: sr_lbl,
        bpm,
        bpmText: format!("{bpm:.1} BPM"),
        bpmShort: format!("{bpm:.0} BPM"),
        metronomeOn: s.client.metronome_enabled,
        looperOpen: s.looper_strip_open,
        chainWrap: s.chain_wrap,
        demoClips: demo_clips,
    }
}

pub(super) fn build_preset_chooser_vm(s: &AppState) -> PresetChooserVm {
    let effective = s.effective_preset_filter(s.preset_filter);
    let filter_str = match effective {
        PresetFilter::All => "all",
        PresetFilter::User => "user",
        PresetFilter::Factory => "factory",
        PresetFilter::Favorites => "favorites",
    }
    .to_string();

    let mut folders = vec![
        FolderRowVm {
            id: String::new(),
            name: "All Presets".into(),
            count: s.client.preset_list.len() as i64,
            depth: 0,
            active: s.preset_chooser_folder.is_empty(),
        },
        FolderRowVm {
            id: "__favorites__".into(),
            name: "Favourites".into(),
            count: s.client.favorite_preset_ids.len() as i64,
            depth: 0,
            active: s.preset_chooser_folder == "__favorites__",
        },
        FolderRowVm {
            id: "__recents__".into(),
            name: "Recents".into(),
            count: s.client.ext.preset_recents.len() as i64,
            depth: 0,
            active: s.preset_chooser_folder == "__recents__",
        },
    ];

    fn push_folders(
        list: &[crate::model_ext::PresetFolder],
        depth: i64,
        active_id: &str,
        out: &mut Vec<FolderRowVm>,
    ) {
        for f in list {
            let mut set = HashSet::new();
            f.collect_all_preset_ids(&mut set);
            out.push(FolderRowVm {
                id: f.id.clone(),
                name: f.name.clone(),
                count: set.len() as i64,
                depth,
                active: active_id == f.id,
            });
            push_folders(&f.children, depth + 1, active_id, out);
        }
    }
    push_folders(&s.client.ext.preset_folders, 0, &s.preset_chooser_folder, &mut folders);

    let q = s.preset_search.text.to_lowercase();
    let factory_on = s.client.ext.feature_enabled("factoryPresetPacks");
    let mut items: Vec<PresetRowVm> = s
        .client
        .preset_list
        .iter()
        .filter(|p| {
            s.client.preset_passes_source(p)
                || (effective == PresetFilter::Favorites && (factory_on || p.source != "factory"))
        })
        .filter(|p| match effective {
            PresetFilter::All => true,
            PresetFilter::Favorites => s.client.favorite_preset_ids.contains(&p.id),
            PresetFilter::Factory => p.source == "factory",
            PresetFilter::User => p.source != "factory",
        })
        .filter(|p| {
            q.is_empty()
                || p.name.to_lowercase().contains(&q)
                || p.category.to_lowercase().contains(&q)
                || p.tags.iter().any(|t| t.to_lowercase().contains(&q))
        })
        .map(|p| {
            let rating = s.client.ext.preset_ratings.get(&p.id).copied().unwrap_or(0) as i64;
            PresetRowVm {
                id: p.id.clone(),
                name: p.name.clone(),
                category: p.category.clone(),
                isFactory: p.source == "factory",
                isActive: s.client.active_preset_id == p.id,
                isFavorite: s.client.favorite_preset_ids.contains(&p.id),
                rating,
                ratingText: if rating > 0 { "★".repeat(rating.clamp(0, 5) as usize) } else { String::new() },
            }
        })
        .collect();
    match s.preset_chooser_sort {
        1 => items.sort_by(|a, b| b.rating.cmp(&a.rating).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))),
        _ => items.sort_by_cached_key(|p| p.name.to_lowercase()),
    }
    let total = items.len() as i64;
    items.truncate(100);
    let sort_label = match s.preset_chooser_sort {
        1 => "Top Rated",
        2 => "Recent",
        _ => "Name A–Z",
    }
    .to_string();

    PresetChooserVm {
        activeTab: s.preset_chooser_tab as i64,
        sortLabel: sort_label,
        filter: filter_str,
        totalCount: total,
        folders,
        items,
    }
}

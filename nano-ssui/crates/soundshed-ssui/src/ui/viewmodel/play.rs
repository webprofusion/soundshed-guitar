//! ViewModel structs & builders for Play stage: Signal Chain, Multi-Rig Mixer, FX Picker, and Effect Panel.

use super::SimpleItemVm;
use crate::app_state::AppState;
use crate::model::{EffectParamInfo, format_param_value, is_mixer_type, norm_from_value};
use crate::model_ext::{
    GUID_DYNAMICS_GATE, GUID_INPUT_ANALYZER, GUID_MULTIBAND_COMP, GUID_MULTIBAND_DIST,
    GUID_MULTIBAND_GATE, GUID_SPATIAL_3D, LoudnessReading,
};
use std::collections::HashSet;

#[derive(Clone, Debug, Default)]
pub struct ChainVm {
    pub collapsed: bool,
    pub iconsMode: bool,
    pub wrap: bool,
    pub mixerView: bool,
    pub hasMultiRig: bool,
    pub compositeEditActive: bool,
    pub compositeEditName: String,
    pub areaHeight: f64,
    pub scenes: Vec<SceneTabVm>,
    pub mixerSlots: Vec<MixerSlotVm>,
    pub pickerCategories: Vec<SimpleItemVm>,
    pub pickerItems: Vec<PickerEffectVm>,
    pub contextNodeName: String,
    pub contextNodeEnabled: bool,
    pub contextX: f64,
    pub contextY: f64,
}

#[derive(Clone, Debug, Default)]
pub struct SceneTabVm {
    pub id: String,
    pub name: String,
    pub active: bool,
    pub renaming: bool,
}

#[derive(Clone, Debug, Default)]
pub struct MixerSlotVm {
    pub id: String,
    pub name: String,
    pub levelNorm: f64,
    pub levelText: String,
    pub panNorm: f64,
    pub panText: String,
    pub muted: bool,
    pub solo: bool,
    pub active: bool,
}

#[derive(Clone, Debug, Default)]
pub struct PickerEffectVm {
    pub id: String,
    pub name: String,
    pub category: String,
    pub icon: String,
    pub favorite: bool,
}

#[derive(Clone, Debug, Default)]
pub struct EffectVm {
    pub hasSelection: bool,
    pub nodeId: String,
    pub title: String,
    pub category: String,
    pub icon: String,
    pub enabled: bool,
    pub renaming: bool,
    pub isBoundary: bool,
    pub hasCustomVisual: bool,
    pub hasPlot: bool,
    pub hasCustomLayout: bool,
    pub useCustomLayout: bool,
    pub customKind: String,
    pub channelMode: String,
    pub dspDrawerOpen: bool,
    pub dspCpuText: String,
    pub dspLatencyText: String,
    pub dspPeakText: String,
    pub resourceLabel: String,
    pub hasResourceSlot: bool,
    pub resourceName: String,
    pub resourceMissing: bool,
    pub useCalibration: bool,
    pub showCalibration: bool,
    pub params: Vec<ParamVm>,
    pub effectPresets: Vec<SimpleItemVm>,
    pub resourcePickerTab: i64,
    pub resourcePickerItems: Vec<SimpleItemVm>,
    pub layoutOptions: Vec<SimpleItemVm>,
    pub analyzerMetrics: Vec<MetricTileVm>,
    pub irCab: IrCabVm,
    pub spatial: SpatialVm,
    pub gateModeIndex: i64,
    pub gateSwellNorm: f64,
    pub gateLearnActive: bool,
    pub gateLearnText: String,
    pub mixerChannels: Vec<MixerSlotVm>,
}

#[derive(Clone, Debug, Default)]
pub struct ParamVm {
    pub key: String,
    pub name: String,
    pub valueText: String,
    pub rawValue: String,
    pub norm: f64,
    pub defaultNorm: f64,
    pub isSwitch: bool,
    pub isEnum: bool,
    pub enumOptionsId: String,
    pub boolVal: bool,
}

#[derive(Clone, Debug, Default)]
pub struct MetricTileVm {
    pub label: String,
    pub value: String,
}

#[derive(Clone, Debug, Default)]
pub struct IrCabVm {
    pub duplicateCabWarning: bool,
    pub irAName: String,
    pub irBName: String,
    pub blendNorm: f64,
    pub blendText: String,
    pub phaseInvert: bool,
    pub delayMsText: String,
    pub alignMode: String,
    pub alignModeIndex: i64,
    pub micsEnabled: bool,
    pub radialNorm: f64,
    pub proximityNorm: f64,
}

#[derive(Clone, Debug, Default)]
pub struct SpatialVm {
    pub modeTitle: String,
    pub coordsText: String,
    pub itdIldText: String,
}


pub(super) fn build_chain_vm(s: &AppState) -> ChainVm {
    let scenes = s
        .client
        .active_preset
        .as_ref()
        .map(|p| {
            p.scenes
                .iter()
                .map(|sc| SceneTabVm {
                    id: sc.id.clone(),
                    name: sc.title.clone(),
                    active: p.active_scene_id == sc.id,
                    renaming: s.scene_rename_id.as_deref() == Some(sc.id.as_str()),
                })
                .collect()
        })
        .unwrap_or_default();

    let mixer_slots: Vec<MixerSlotVm> = s
        .client
        .ext
        .mixer
        .active_preset_ids
        .iter()
        .map(|pid| {
            let sl = s.client.ext.mixer.slots.get(pid);
            let mix = sl.map(|x| x.mix).unwrap_or(1.0);
            let pan = sl.map(|x| x.pan).unwrap_or(0.0);
            let name = s
                .client
                .find_preset_summary(pid)
                .map(|p| p.name.clone())
                .unwrap_or_else(|| pid.clone());
            MixerSlotVm {
                id: pid.clone(),
                name,
                levelNorm: mix.clamp(0.0, 1.0),
                levelText: format!("{:.0}%", mix * 100.0),
                panNorm: ((pan + 1.0) * 0.5).clamp(0.0, 1.0),
                panText: if pan.abs() < 0.03 {
                    "C".into()
                } else if pan < 0.0 {
                    format!("L{:.0}", -pan * 100.0)
                } else {
                    format!("R{:.0}", pan * 100.0)
                },
                muted: sl.is_some_and(|x| x.muted),
                solo: sl.is_some_and(|x| x.solo),
                active: s.client.active_preset_id == *pid,
            }
        })
        .collect();

    let q = s.picker_search.text.trim().to_lowercase();
    let cat_filter = s.picker_category.as_str();
    let mut cats = vec![SimpleItemVm {
        id: "all".into(),
        name: "All Effects".into(),
        detail: String::new(),
        active: cat_filter.eq_ignore_ascii_case("all") || cat_filter.is_empty(),
        badge: String::new(),
    }];
    let mut seen_cat = HashSet::new();
    for eff in &s.client.catalog {
        if !eff.catalog_hidden && !eff.category.is_empty() && seen_cat.insert(eff.category.clone()) {
            let cnt = s.client.catalog.iter().filter(|e| !e.catalog_hidden && e.category == eff.category).count();
            cats.push(SimpleItemVm {
                id: eff.category.clone(),
                name: eff.category.clone(),
                detail: cnt.to_string(),
                active: cat_filter.eq_ignore_ascii_case(&eff.category),
                badge: String::new(),
            });
        }
    }
    if s.client.ext.feature_enabled("compositeEffects") {
        cats.push(SimpleItemVm {
            id: "composites".into(),
            name: "Composites".into(),
            detail: s.client.ext.composites.len().to_string(),
            active: cat_filter.eq_ignore_ascii_case("composites"),
            badge: String::new(),
        });
    }

    let mut picker_items = if s.effect_picker.is_some() {
        s.client
            .catalog
            .iter()
            .filter(|e| !e.catalog_hidden && !is_mixer_type(&e.effect_type))
            .filter(|e| {
                cat_filter.is_empty()
                    || cat_filter.eq_ignore_ascii_case("all")
                    || e.category.eq_ignore_ascii_case(cat_filter)
            })
            .filter(|e| {
                q.is_empty()
                    || e.name.to_lowercase().contains(&q)
                    || e.category.to_lowercase().contains(&q)
            })
            .map(|e| PickerEffectVm {
                id: e.effect_type.clone(),
                name: e.name.clone(),
                category: e.category.clone(),
                icon: s.assets.presentation.icon_for(&e.effect_type, &e.category),
                favorite: false,
            })
            .collect()
    } else {
        Vec::new()
    };
    if s.effect_picker.is_some()
        && (cat_filter.is_empty()
            || cat_filter.eq_ignore_ascii_case("all")
            || cat_filter.eq_ignore_ascii_case("composites"))
    {
        for c in &s.client.ext.composites {
            if q.is_empty() || c.name.to_lowercase().contains(&q) {
                picker_items.push(PickerEffectVm {
                    id: format!("composite:{}", c.id),
                    name: c.name.clone(),
                    category: "Composite".into(),
                    icon: "ui-chain".into(),
                    favorite: false,
                });
            }
        }
    }

    let (ctx_name, ctx_enabled, ctx_x, ctx_y) = if let Some(ctx) = &s.context_menu {
        let node = s
            .client
            .active_preset
            .as_ref()
            .and_then(|p| p.graph.find_node(&ctx.node_id));
        (
            node.map(|n| s.client.node_display_name(n)).unwrap_or_default(),
            node.map(|n| n.enabled).unwrap_or(true),
            ctx.x as f64,
            ctx.y as f64,
        )
    } else {
        (String::new(), true, 0.0, 0.0)
    };

    ChainVm {
        collapsed: s.chain_collapsed,
        iconsMode: s.chain_icons_mode,
        wrap: s.chain_wrap,
        mixerView: s.chain_mixer_view,
        hasMultiRig: mixer_slots.len() > 1,
        compositeEditActive: s.client.ext.composite_edit.active,
        compositeEditName: s.client.ext.composite_edit.name.clone(),
        areaHeight: if s.chain_icons_mode { 92.0 } else { s.chain_area_height as f64 },
        scenes,
        mixerSlots: mixer_slots,
        pickerCategories: cats,
        pickerItems: picker_items,
        contextNodeName: ctx_name,
        contextNodeEnabled: ctx_enabled,
        contextX: ctx_x,
        contextY: ctx_y,
    }
}

pub(super) fn build_effect_vm(s: &AppState) -> EffectVm {
    let Some(node) = s
        .client
        .active_preset
        .as_ref()
        .and_then(|p| p.graph.find_node(&s.selected_node_id))
    else {
        return EffectVm::default();
    };
    let info = s.client.find_effect_type(&node.node_type);
    let category = info.map(|e| e.category.as_str()).unwrap_or("utility");
    let title = s.client.node_display_name(node);
    let icon = s.assets.presentation.icon_for(&node.node_type, category);
    let is_boundary = node.id == crate::model::INPUT_NODE_ID || node.id == crate::model::OUTPUT_NODE_ID;

    let custom_kind = if node.node_type.eq_ignore_ascii_case(crate::model::GUID_IR_CAB) {
        "ir_cab"
    } else if node.node_type.eq_ignore_ascii_case(crate::model::GUID_GRAPHIC_EQ) {
        "geq"
    } else if node.node_type.eq_ignore_ascii_case(crate::model::GUID_SIMPLE_CAB) {
        "simple_cab"
    } else if node.node_type.eq_ignore_ascii_case(GUID_DYNAMICS_GATE)
        || node.node_type.eq_ignore_ascii_case(GUID_MULTIBAND_GATE)
    {
        "noise_gate"
    } else if node.node_type.eq_ignore_ascii_case(GUID_MULTIBAND_COMP)
        || node.node_type.eq_ignore_ascii_case(GUID_MULTIBAND_DIST)
    {
        "multiband"
    } else if node.node_type.eq_ignore_ascii_case(GUID_INPUT_ANALYZER) {
        "analyzer"
    } else if node.node_type.eq_ignore_ascii_case(GUID_SPATIAL_3D) {
        "spatial"
    } else if node.node_type.eq_ignore_ascii_case(crate::model::GUID_MIXER) {
        "mixer"
    } else {
        ""
    }
    .to_string();

    let has_plot = node.node_type.eq_ignore_ascii_case(crate::model::GUID_PARAMETRIC_EQ)
        || node.node_type.eq_ignore_ascii_case(crate::model::GUID_IR_CAB)
        || node.node_type.eq_ignore_ascii_case(crate::model::GUID_SIMPLE_CAB)
        || node.node_type.eq_ignore_ascii_case(GUID_DYNAMICS_GATE);

    let params: Vec<ParamVm> = info
        .map(|ei| {
            ei.parameters
                .iter()
                .filter(|p| !p.advanced)
                .map(|p: &EffectParamInfo| {
                    let v = node.param(&p.key, p.default_value);
                    let is_sw = crate::model::is_switch_param(p);
                    let is_enum = !is_sw && p.labels.len() > 2;
                    ParamVm {
                        key: p.key.clone(),
                        name: p.name.clone(),
                        valueText: format_param_value(p, v),
                        rawValue: format!("{v:.2}"),
                        norm: norm_from_value(p, v),
                        defaultNorm: norm_from_value(p, p.default_value),
                        isSwitch: is_sw,
                        isEnum: is_enum,
                        enumOptionsId: if is_enum { format!("param:{}", p.key) } else { String::new() },
                        boolVal: v >= (p.min_value + p.max_value) * 0.5,
                    }
                })
                .collect()
        })
        .unwrap_or_default();

    let az = &s.client.ext.analyzer;
    let l = &s.client.ext.dsp_perf.node_loudness;
    let analyzer_metrics = if custom_kind == "analyzer" {
        vec![
            MetricTileVm { label: "PEAK dBFS".into(), value: format!("{:.1}", az.peak_dbfs) },
            MetricTileVm { label: "RMS dBFS".into(), value: format!("{:.1}", az.rms_dbfs) },
            MetricTileVm { label: "PEAK %FS".into(), value: format!("{:.1}%", az.peak_percent) },
            MetricTileVm { label: "RMS %FS".into(), value: format!("{:.1}%", az.rms_percent) },
            MetricTileVm { label: "RMS dBu".into(), value: format!("{:.1}", az.rms_dbu) },
            MetricTileVm { label: "RMS dBV".into(), value: format!("{:.1}", az.rms_dbv) },
            MetricTileVm { label: "RMS Vrms".into(), value: format!("{:.3} V", az.rms_volts) },
            MetricTileVm { label: "MOMENTARY".into(), value: LoudnessReading::fmt_lufs(l.momentary) },
            MetricTileVm { label: "SHORT-TERM".into(), value: LoudnessReading::fmt_lufs(l.short_term) },
            MetricTileVm { label: "INTEGRATED".into(), value: LoudnessReading::fmt_lufs(l.integrated) },
            MetricTileVm { label: "MODE".into(), value: if az.stereo { "Stereo".into() } else { "Mono".into() } },
            MetricTileVm { label: "CHANNELS".into(), value: format!("{}", az.active_channels.max(2)) },
        ]
    } else {
        Vec::new()
    };

    let has_resource = info.is_some_and(|e| e.requires_resource);
    let resolve_res_name = |r: &crate::model::ResourceRef| -> String {
        if !r.resource_id.is_empty() {
            if let Some(lib) = s
                .client
                .resources
                .values()
                .flatten()
                .find(|x| x.id == r.resource_id)
            {
                return lib.name.clone();
            }
            return r.resource_id.clone();
        }
        if !r.file_path.is_empty() {
            return std::path::Path::new(&r.file_path)
                .file_name()
                .and_then(|f| f.to_str())
                .unwrap_or(&r.file_path)
                .to_string();
        }
        r.embedded_id.clone()
    };
    let res_name = node
        .resource_at(0)
        .map(&resolve_res_name)
        .unwrap_or_else(|| "Select model or IR…".into());

    let ir_a_name = node
        .resource_at(0)
        .map(&resolve_res_name)
        .unwrap_or_else(|| "None".into());
    let ir_b_name = node
        .resource_at(1)
        .map(&resolve_res_name)
        .unwrap_or_else(|| "None".into());
    let blend = node.param("irBlend", 0.0);
    let delay_ms = node.param("irBDelayMs", 0.0);

    let sp = &s.client.ext.spatial;
    let az_deg = node.param("azimuth", 0.0);
    let elev_deg = node.param("elevation", 0.0);
    let dist = node.param("distance", 1.0);

    let reading = s.client.telemetry.nodes.get(&node.id).copied().unwrap_or_default();
    let eff_presets = info
        .map(|ei| {
            ei.presets
                .iter()
                .map(|ep| SimpleItemVm {
                    id: ep.id.clone(),
                    name: ep.name.clone(),
                    detail: ep.source.clone(),
                    active: false,
                    badge: String::new(),
                })
                .collect()
        })
        .unwrap_or_default();

    let sr = s.client.ext.dsp_perf.sample_rate.max(48000.0);
    let node_lat_ms = s
        .client
        .ext
        .dsp_perf
        .node_latency_samples
        .get(&node.id)
        .copied()
        .unwrap_or(0) as f64
        / sr
        * 1000.0;
    let node_cpu_us = s
        .client
        .ext
        .dsp_perf
        .node_times_us
        .get(&node.id)
        .copied()
        .unwrap_or(0.0);

    let duplicate_cab_warn = custom_kind == "ir_cab"
        && s.client.active_preset.as_ref().is_some_and(|p| {
            p.graph
                .nodes
                .iter()
                .filter(|n| n.id != node.id && n.enabled)
                .any(|n| {
                    n.node_type.eq_ignore_ascii_case(crate::model::GUID_IR_CAB)
                        || n.node_type.eq_ignore_ascii_case(crate::model::GUID_SIMPLE_CAB)
                })
        });
    let layout_opts: Vec<SimpleItemVm> = s
        .client
        .ext
        .layout_library
        .by_effect_type
        .get(&node.node_type)
        .map(|list| {
            list.iter()
                .map(|l| SimpleItemVm {
                    id: l.layout_id.clone(),
                    name: if l.layout.name.is_empty() { l.layout_id.clone() } else { l.layout.name.clone() },
                    detail: String::new(),
                    active: l.is_default,
                    badge: String::new(),
                })
                .collect()
        })
        .unwrap_or_default();
    let mixer_channels: Vec<MixerSlotVm> = if custom_kind == "mixer" {
        (1..=4)
            .map(|ch| {
                let lv = node.param(&format!("channel{ch}Level"), 1.0);
                let pn = node.param(&format!("channel{ch}Pan"), 0.0);
                MixerSlotVm {
                    id: format!("{ch}"),
                    name: format!("Input {ch}"),
                    levelNorm: (lv / 2.0).clamp(0.0, 1.0),
                    levelText: format!("{:.0}%", lv * 100.0),
                    panNorm: ((pn + 1.0) * 0.5).clamp(0.0, 1.0),
                    panText: if pn.abs() < 0.03 {
                        "C".into()
                    } else if pn < 0.0 {
                        format!("L{:.0}", -pn * 100.0)
                    } else {
                        format!("R{:.0}", pn * 100.0)
                    },
                    muted: node.param(&format!("channel{ch}Mute"), 0.0) >= 0.5,
                    solo: node.param(&format!("channel{ch}Solo"), 0.0) >= 0.5,
                    active: true,
                }
            })
            .collect()
    } else {
        Vec::new()
    };

    EffectVm {
        hasSelection: true,
        nodeId: node.id.clone(),
        title,
        category: category.to_string(),
        icon,
        enabled: node.enabled,
        renaming: s.effect_rename_node_id.as_deref() == Some(node.id.as_str()),
        isBoundary: is_boundary,
        hasCustomVisual: !custom_kind.is_empty(),
        hasPlot: has_plot,
        hasCustomLayout: !layout_opts.is_empty(),
        useCustomLayout: false,
        customKind: custom_kind,
        channelMode: match node.channel_mode.as_str() {
            "mono" => "Mono",
            "monoL" => "Mono L",
            "monoR" => "Mono R",
            _ => "Follow",
        }
        .to_string(),
        dspDrawerOpen: s.effect_dsp_drawer_open,
        dspCpuText: format!("{:.2} ms", node_cpu_us / 1000.0),
        dspLatencyText: format!("{:.1} ms", node_lat_ms),
        dspPeakText: format!("{:.1} dBFS", reading.peak_db),
        resourceLabel: info.map(|e| e.resource_type.to_uppercase()).unwrap_or_else(|| "MODEL".into()),
        hasResourceSlot: has_resource,
        resourceName: res_name,
        resourceMissing: s.client.missing_node_resources.contains(&node.id),
        useCalibration: node.param("useCalibration", 0.0) >= 0.5,
        showCalibration: info.is_some_and(|e| e.resource_type.eq_ignore_ascii_case("nam")),
        params,
        effectPresets: eff_presets,
        resourcePickerTab: s.resource_picker_tab as i64,
        resourcePickerItems: build_resource_picker_items(s),
        layoutOptions: layout_opts,
        analyzerMetrics: analyzer_metrics,
        irCab: IrCabVm {
            duplicateCabWarning: duplicate_cab_warn,
            irAName: ir_a_name,
            irBName: ir_b_name,
            blendNorm: blend.clamp(0.0, 1.0),
            blendText: format!("{:.0}% / {:.0}%", (1.0 - blend) * 100.0, blend * 100.0),
            phaseInvert: node.param("irBPhaseInvert", 0.0) >= 0.5,
            delayMsText: format!("{delay_ms:+.2} ms"),
            alignMode: if node.param("irAlignMode", 0.0) >= 0.5 { "Peak".into() } else { "X-Corr".into() },
            alignModeIndex: if node.param("irAlignMode", 0.0) >= 0.5 { 1 } else { 0 },
            micsEnabled: node.param("micsEnabled", 0.0) >= 0.5,
            radialNorm: node.param("micRadial", 0.5).clamp(0.0, 1.0),
            proximityNorm: node.param("micProximity", 0.5).clamp(0.0, 1.0),
        },
        spatial: SpatialVm {
            modeTitle: if node.param("mode", 0.0) >= 0.5 {
                "3D SPATIAL RADAR · SPEAKERS".into()
            } else {
                "3D SPATIAL RADAR · HEADPHONES".into()
            },
            coordsText: format!("Azimuth: {az_deg:+.0}°   Elevation: {elev_deg:+.0}°   Distance: {dist:.2} m"),
            itdIldText: format!("ITD: {:.0} µs   ILD: {:+.1} dB", sp.itd_us, sp.ild_db),
        },
        gateModeIndex: node.param("mode", 0.0).round().clamp(0.0, 2.0) as i64,
        gateSwellNorm: ((node.param("swellMs", 120.0) - 10.0) / 990.0).clamp(0.0, 1.0),
        gateLearnActive: s.client.ext.gate_learn.state == "listening",
        gateLearnText: s.client.ext.gate_learn.reason.clone(),
        mixerChannels: mixer_channels,
    }
}

fn build_resource_picker_items(s: &AppState) -> Vec<SimpleItemVm> {
    let Some(rp) = &s.resource_picker else {
        return Vec::new();
    };
    let q = s.resource_search.text.trim().to_lowercase();
    s.client
        .resources
        .get(&rp.resource_type)
        .map(|list| {
            list.iter()
                .filter(|r| q.is_empty() || r.name.to_lowercase().contains(&q))
                .take(80)
                .map(|r| SimpleItemVm {
                    id: r.id.clone(),
                    name: r.name.clone(),
                    detail: r.category.clone(),
                    active: false,
                    badge: r.architecture.clone(),
                })
                .collect()
        })
        .unwrap_or_default()
}

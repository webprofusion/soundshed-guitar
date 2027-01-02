use crate::app_config;
use crate::eq_bands;
use crate::i18n::tr;
use crate::model_ext::ExtendedState;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};

pub const INPUT_NODE_ID: &str = "__input__";
pub const OUTPUT_NODE_ID: &str = "__output__";
/// The global chain's Pickup Match.
pub const GLOBAL_PICKUP_NODE_ID: &str = "global_pickup";
/// The Input and Output nodes' gain in dB (`kBoundaryGainParam` in PresetTypes.h).
pub const BOUNDARY_GAIN_PARAM: &str = "gainDb";

// Well-known effect GUIDs (matching core/src/dsp/EffectGuids.h)
pub const GUID_NAM_AMP: &str = app_config::effect_guids::AMP_NAM_OPTIMIZED;
pub const GUID_NAM_PEDAL: &str = app_config::effect_guids::FX_NAM;
pub const GUID_IR_CAB: &str = app_config::effect_guids::CAB_IR;
pub const GUID_SIMPLE_CAB: &str = app_config::effect_guids::CAB_SIMPLE;
pub const GUID_PARAMETRIC_EQ: &str = app_config::effect_guids::EQ_PARAMETRIC;
pub const GUID_GRAPHIC_EQ: &str = app_config::effect_guids::EQ_GRAPHIC;
pub const GUID_SPLITTER: &str = app_config::effect_guids::SPLITTER;
pub const GUID_MIXER: &str = app_config::effect_guids::MIXER;

/// Canonical classification of well-known built-in effect types so views can match on an enum
/// instead of repeating ad-hoc case-insensitive GUID chains.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EffectKind {
    NamAmp,
    NamPedal,
    NamBlend,
    IrCab,
    SimpleCab,
    ParametricEq,
    GraphicEq,
    PitchTrackingEq,
    DynamicsGate,
    MultibandGate,
    MultibandComp,
    MultibandDist,
    InputAnalyzer,
    Spatial3d,
    PitchShift,
    Harmonizer,
    TransposeStft,
    TransposeHybrid,
    PickupMatch,
    PluginHost,
    WasmHost,
    Splitter,
    Mixer,
    Generic,
}

impl EffectKind {
    pub fn from_type_id(node_type: &str) -> Self {
        use crate::model_ext::*;

        if node_type.eq_ignore_ascii_case(GUID_NAM_AMP) {
            Self::NamAmp
        } else if node_type.eq_ignore_ascii_case(GUID_NAM_PEDAL) {
            Self::NamPedal
        } else if node_type.eq_ignore_ascii_case(GUID_AMP_NAM_BLEND) {
            Self::NamBlend
        } else if node_type.eq_ignore_ascii_case(GUID_IR_CAB) {
            Self::IrCab
        } else if node_type.eq_ignore_ascii_case(GUID_SIMPLE_CAB) {
            Self::SimpleCab
        } else if node_type.eq_ignore_ascii_case(GUID_PARAMETRIC_EQ) {
            Self::ParametricEq
        } else if node_type.eq_ignore_ascii_case(GUID_GRAPHIC_EQ) {
            Self::GraphicEq
        } else if node_type.eq_ignore_ascii_case(GUID_EQ_PITCH_TRACKING) {
            Self::PitchTrackingEq
        } else if node_type.eq_ignore_ascii_case(GUID_DYNAMICS_GATE) {
            Self::DynamicsGate
        } else if node_type.eq_ignore_ascii_case(GUID_MULTIBAND_GATE) {
            Self::MultibandGate
        } else if node_type.eq_ignore_ascii_case(GUID_MULTIBAND_COMP) {
            Self::MultibandComp
        } else if node_type.eq_ignore_ascii_case(GUID_MULTIBAND_DIST) {
            Self::MultibandDist
        } else if node_type.eq_ignore_ascii_case(GUID_INPUT_ANALYZER) {
            Self::InputAnalyzer
        } else if node_type.eq_ignore_ascii_case(GUID_SPATIAL_3D) {
            Self::Spatial3d
        } else if node_type.eq_ignore_ascii_case(GUID_PITCH_SHIFT) {
            Self::PitchShift
        } else if node_type.eq_ignore_ascii_case(GUID_HARMONIZER) {
            Self::Harmonizer
        } else if node_type.eq_ignore_ascii_case(GUID_TRANSPOSE_STFT) {
            Self::TransposeStft
        } else if node_type.eq_ignore_ascii_case(GUID_TRANSPOSE_HYBRID) {
            Self::TransposeHybrid
        } else if node_type.eq_ignore_ascii_case(GUID_PICKUP_MATCH) {
            Self::PickupMatch
        } else if node_type.eq_ignore_ascii_case(GUID_PLUGIN_HOST) {
            Self::PluginHost
        } else if node_type.eq_ignore_ascii_case(GUID_WASM_HOST) {
            Self::WasmHost
        } else if node_type.eq_ignore_ascii_case(GUID_SPLITTER) {
            Self::Splitter
        } else if node_type.eq_ignore_ascii_case(GUID_MIXER) {
            Self::Mixer
        } else {
            Self::Generic
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ResourceRef {
    pub resource_type: String,
    pub resource_id: String,
    pub file_path: String,
    pub embedded_id: String,
    /// What the preset records about the file: its provider, its hash.
    pub source: Value,
}

impl ResourceRef {
    pub fn is_empty(&self) -> bool {
        self.resource_id.is_empty() && self.file_path.is_empty() && self.embedded_id.is_empty()
    }
}

#[derive(Clone, Debug, Default)]
pub struct GraphNode {
    pub id: String,
    pub node_type: String,
    /// What the preset files the node under, when it says: a Neural FX pedal is "fx", its type "amp".
    pub category: String,
    pub title: String,
    pub label: String,
    pub enabled: bool,
    pub channel_mode: String,
    pub params: BTreeMap<String, f64>,
    pub config: BTreeMap<String, String>,
    pub resource: Option<ResourceRef>,
    pub resources: Vec<ResourceRef>,
}

impl GraphNode {
    pub fn effect_kind(&self) -> EffectKind {
        EffectKind::from_type_id(&self.node_type)
    }

    pub fn param(&self, key: &str, default: f64) -> f64 {
        self.params.get(key).copied().unwrap_or(default)
    }

    pub fn resource_at(&self, index: usize) -> Option<&ResourceRef> {
        if index == 0 {
            if let Some(r) = self.resources.first().filter(|r| !r.is_empty()) {
                return Some(r);
            }

            return self.resource.as_ref().filter(|r| !r.is_empty());
        }

        self.resources.get(index).filter(|r| !r.is_empty())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct GraphEdge {
    pub from: String,
    pub to: String,
    pub from_port: i32,
    pub to_port: i32,
}

#[derive(Clone, Debug, Default)]
pub struct SignalGraph {
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<GraphEdge>,
}

impl SignalGraph {
    pub fn find_node(&self, id: &str) -> Option<&GraphNode> {
        self.nodes.iter().find(|n| n.id == id)
    }

    pub fn find_node_mut(&mut self, id: &str) -> Option<&mut GraphNode> {
        self.nodes.iter_mut().find(|n| n.id == id)
    }
}

#[derive(Clone, Debug, Default)]
pub struct PresetScene {
    pub id: String,
    pub title: String,
    pub graph: SignalGraph,
}

#[derive(Clone, Debug, Default)]
pub struct Preset {
    pub id: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub tags: Vec<String>,
    pub designed_peak_input_dbfs: Option<f64>,
    pub graph: SignalGraph,
    pub scenes: Vec<PresetScene>,
    pub active_scene_id: String,
    /// The preset as the engine last sent it. A full resend (undo, redo, A/B) starts from this so
    /// fields the UI does not model (scene overrides, hosted plugin state, metadata) survive.
    pub raw: Option<serde_json::Value>,
}

#[derive(Clone, Debug, Default)]
pub struct PresetSummary {
    pub id: String,
    pub name: String,
    pub category: String,
    pub source: String,
    pub description: String,
    pub tags: Vec<String>,
    /// The names of its effects and of the models and IRs they play, for the search.
    pub contents: Vec<String>,
    /// The Tone Sharing item this preset was installed from (`toneSharingOrigin.itemId`), if any.
    pub tone_sharing_item_id: String,
    /// The Tone Sharing pack it came in (`toneSharingOrigin.importedFromPackId`), if any.
    pub tone_sharing_pack_id: String,
}

#[derive(Clone, Debug, Default)]
pub struct ParamLabelInfo {
    pub group: String,
    pub subgroup: String,
    pub icon: String,
    pub detail: String,
}

#[derive(Clone, Debug, Default)]
pub struct EffectParamInfo {
    pub key: String,
    pub name: String,
    pub unit: String,
    pub group: String,
    pub min_value: f64,
    pub max_value: f64,
    pub default_value: f64,
    pub step: f64,
    pub advanced: bool,
    pub log_taper: bool,
    pub labels: Vec<String>,
    pub label_info: Vec<ParamLabelInfo>,
    pub control: String,
    pub visible_when_key: String,
    pub visible_when_values: Vec<i32>,
}

#[derive(Clone, Debug, Default)]
pub struct EffectPresetInfo {
    pub id: String,
    pub name: String,
    pub source: String,
    pub parameters: BTreeMap<String, f64>,
    /// A factory preset's parameterOrder: these keys are set first, in this order.
    pub parameter_order: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct ExposedResourceInfo {
    pub resource_id: String,
    pub display_name: String,
    pub resource_type: String,
    pub resource_index: i32,
}

#[derive(Clone, Debug, Default)]
pub struct EffectTypeInfo {
    pub effect_type: String,
    pub name: String,
    pub category: String,
    pub requires_resource: bool,
    pub resource_type: String,
    pub parameters: Vec<EffectParamInfo>,
    pub presets: Vec<EffectPresetInfo>,
    pub exposed_resources: Vec<ExposedResourceInfo>,
    pub catalog_hidden: bool,
    pub description: String,
}

impl EffectTypeInfo {
    pub fn find_param(&self, key: &str) -> Option<&EffectParamInfo> {
        self.parameters.iter().find(|p| p.key == key)
    }
}

#[derive(Clone, Debug, Default)]
pub struct LibraryResource {
    pub id: String,
    pub name: String,
    pub resource_type: String,
    pub category: String,
    pub creator: String,
    pub architecture: String,
    pub architecture_version: String,
    pub gear: String,
    pub tone_type: String,
    pub file_path: String,
    pub image_url: String,
    pub tags: Vec<String>,
    pub favorite: bool,
    pub input_level_dbu: Option<f64>,
    pub output_level_dbu: Option<f64>,
    pub file_missing: bool,
    pub sample_rate: i32,
    pub size_bytes: u64,
    pub modified_ms: u64,
    pub content_hash: String,
    /// Where it was downloaded from (metadata provider/providerKey), to match a preset's saved source.
    pub provider: String,
    pub provider_key: String,
    pub esr: Option<f64>,
    /// True when the app keeps its own copy of the file (imported or downloaded), as the
    /// engine's `inAppData` says. Only these are candidates for "Remove unused".
    pub in_app_data: Option<bool>,
    /// Whether a preset or blend uses it, as the engine's `inUse` says.
    pub in_use: bool,
    /// Where it came from: "tone3000", "built-in", "local", "imported" or "unknown".
    pub origin: String,
    /// The pack it came with (`resourceBrowser/libraryPacks.ts` `libraryPackOf`): its TONE3000
    /// tone (`tone:<id>`) or its factory archive (`archive:<key>`); empty for the user's own files.
    pub pack_key: String,
    /// The pack's title; empty when the pack carries none (named from its models when grouped).
    pub pack_title: String,
    pub description: String,
    /// The entry's metadata as the engine sent it, by key.
    pub metadata: std::sync::Arc<[(String, String)]>,
    /// The hash of the file's bytes, which an index entry of the same file has too.
    pub file_hash: String,
    /// The presets, blends, combos and chains that use it.
    pub used_by: std::sync::Arc<[crate::model_ext::ResourceUse]>,
}

#[derive(Clone, Debug)]
pub struct GlobalEqBand {
    pub freq_hz: f64,
    pub gain_db: f64,
    pub q: f64,
    /// The choice of filter, as its parameter has it (`eq_bands::band_kind`).
    pub type_value: f64,
}

#[derive(Clone, Debug)]
pub struct GlobalChainConfig {
    pub input_gain_db: f64,
    pub input_mode: String,
    pub gate_enabled: bool,
    pub gate_threshold_db: f64,
    pub gate_attack_ms: f64,
    pub gate_hold_ms: f64,
    pub gate_release_ms: f64,
    pub gate_hysteresis_db: f64,
    pub gate_range_db: f64,
    pub gate_stereo_link: bool,
    pub gate_mode: i32,     // 0 = Gate, 1 = Swell
    pub gate_swell_ms: f64, // 50..3000 ms
    pub pickup_enabled: bool,
    pub pickup_params: BTreeMap<String, f64>,
    pub transpose_semitones: f64,
    pub transpose_mix: f64,
    pub transpose_low_latency: bool, // the engine: Low Latency, or High Quality
    pub transpose_smooth_chords: bool,
    pub transpose_tone_correction: f64, // percent, 0 is off
    pub eq_enabled: bool,
    pub eq_bands: [GlobalEqBand; eq_bands::MAX_BANDS],
    pub eq_band_count: usize,
    pub doubler_enabled: bool,
    pub doubler_delay_ms: f64,
    pub doubler_mix: f64,
    pub doubler_detune: f64,
    pub output_gain_db: f64,
    pub limiter_enabled: bool,
}

impl GlobalChainConfig {
    /// The global Pickup Match as the node it is.
    pub fn pickup_node(&self) -> GraphNode {
        GraphNode {
            id: GLOBAL_PICKUP_NODE_ID.to_string(),
            node_type: crate::model_ext::GUID_PICKUP_MATCH.to_string(),
            enabled: self.pickup_enabled,
            params: self.pickup_params.clone(),
            ..Default::default()
        }
    }
}

impl Default for GlobalChainConfig {
    fn default() -> Self {
        Self {
            input_gain_db: 0.0,
            input_mode: "mono1".to_string(),
            gate_enabled: false,
            gate_threshold_db: -60.0,
            gate_attack_ms: 1.0,
            gate_hold_ms: 50.0,
            gate_release_ms: 120.0,
            gate_hysteresis_db: 6.0,
            gate_range_db: -80.0,
            gate_stereo_link: true,
            gate_mode: 0,
            gate_swell_ms: 800.0,
            pickup_enabled: false,
            pickup_params: BTreeMap::new(),
            transpose_semitones: 0.0,
            transpose_mix: 1.0,
            transpose_low_latency: true,
            transpose_smooth_chords: false,
            transpose_tone_correction: 30.0,
            eq_enabled: false,
            eq_bands: std::array::from_fn(|i| GlobalEqBand {
                freq_hz: eq_bands::EQ_BANDS[i].fdef,
                gain_db: 0.0,
                q: eq_bands::EQ_BANDS[i].qdef,
                type_value: 0.0,
            }),
            eq_band_count: eq_bands::STANDARD_BANDS,
            doubler_enabled: false,
            doubler_delay_ms: 6.0,
            doubler_mix: 0.5,
            doubler_detune: 0.0,
            output_gain_db: 0.0,
            limiter_enabled: false,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct LevelReading {
    pub peak_db: f64,
    pub rms_db: f64,
    pub clip_count: i32,
    pub clipped: bool,
    pub channel_count: i32,
    /// 2-second peak hold in dBFS (WebView `vuMeter.ts` `VU_PEAK_HOLD_MS = 2000`).
    pub peak_hold_db: f64,
    pub peak_hold_at: Option<std::time::Instant>,
    /// Ballistic VU needle position `0..=1` driven by RMS (`0 VU = -18 dBFS`, `+3 VU` stop).
    pub vu_rms_norm: f32,
    /// PPM red peak dot position `0..=1` with `20 dB / 1.7 s` decay.
    pub vu_peak_db: f64,
    pub vu_updated_at: Option<std::time::Instant>,
}

impl Default for LevelReading {
    fn default() -> Self {
        Self {
            peak_db: -120.0,
            rms_db: -120.0,
            clip_count: 0,
            clipped: false,
            channel_count: 0,
            peak_hold_db: -120.0,
            peak_hold_at: None,
            vu_rms_norm: 0.0,
            vu_peak_db: -120.0,
            vu_updated_at: None,
        }
    }
}

impl LevelReading {
    /// Updates ballistic VU needle (`0.54` RMS smoothing, `0 VU = -18 dBFS`), PPM peak dot
    /// (`20 dB / 1.7 s` fall), and 2-second peak hold from a freshly parsed reading.
    pub fn update_from(&mut self, fresh: LevelReading, now: std::time::Instant) {
        let dt = self
            .vu_updated_at
            .map(|prev| now.duration_since(prev).as_secs_f64().clamp(0.0, 0.25))
            .unwrap_or(0.033);
        self.peak_db = fresh.peak_db;
        self.rms_db = fresh.rms_db;
        self.clip_count = fresh.clip_count;
        self.clipped = fresh.clipped;
        self.channel_count = fresh.channel_count;

        // 2-second peak hold
        let hold_expired = self
            .peak_hold_at
            .is_none_or(|t| now.duration_since(t).as_secs_f64() >= 2.0);

        if hold_expired || fresh.peak_db >= self.peak_hold_db {
            self.peak_hold_db = fresh.peak_db;
            self.peak_hold_at = Some(now);
        }

        // Studio 1973 VU RMS needle: 0 VU = -18 dBFS, +3 VU = -15 dBFS -> linear amp ratio / sqrt(2)
        let target_rms_norm = if fresh.rms_db.is_finite() && fresh.rms_db > -60.0 {
            let vu_linear = 10.0_f64.powf((fresh.rms_db + 18.0) / 20.0) / std::f64::consts::SQRT_2;
            vu_linear.clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        let alpha = (1.0 - (1.0 - 0.54_f64).powf((dt / 0.033).max(0.1))) as f32;
        self.vu_rms_norm += (target_rms_norm - self.vu_rms_norm) * alpha.clamp(0.05, 1.0);

        // PPM red peak dot: instant attack, 20 dB / 1.7 s fall
        let decay_db = (20.0 / 1.7) * dt;
        let decayed = (self.vu_peak_db - decay_db).max(-120.0);
        self.vu_peak_db = if fresh.peak_db.is_finite() {
            fresh.peak_db.max(decayed)
        } else {
            decayed
        };
        self.vu_updated_at = Some(now);
    }
}

#[derive(Clone, Debug, Default)]
pub struct TelemetryState {
    pub input: LevelReading,
    pub output: LevelReading,
    pub nodes: HashMap<String, LevelReading>,
    pub sample_rate: f64,
}

#[derive(Clone, Debug, Default)]
pub struct ResponseCurve {
    pub node_id: String,
    pub freqs_hz: Vec<f64>,
    pub mags_db: Vec<f64>,
}

#[derive(Clone, Debug, Default)]
pub struct DemoClip {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Chain,
    Effect,
    Tones,
    Jam,
    Setlist,
    Settings,
    /// In a small window; a larger one has the tuner in a dialog.
    Tuner,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DensityMode {
    Auto,
    Full,
    Compact,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PickerTarget {
    AppendEnd,
    InsertOnEdge(GraphEdge),
    ReplaceNode(String),
}

#[derive(Clone, Debug, Default)]
pub struct ResourcePickerState {
    pub node_id: String,
    pub resource_type: String,
    pub resource_index: i32,
    pub search: String,
    pub category: String,
    pub original_resource_id: String,
    pub original_file_path: String,
    pub original_source: Value,
}

#[derive(Clone, Debug)]
pub struct ContextMenuState {
    pub node_id: String,
    pub x: f32,
    pub y: f32,
}

// ── Parameter formatting & tapering (matching ParamFormat.cpp) ──────────────────

pub fn boundary_gain_param() -> EffectParamInfo {
    EffectParamInfo {
        key: BOUNDARY_GAIN_PARAM.to_string(),
        name: tr("common.gain2").to_string(),
        unit: "dB".to_string(),
        group: String::new(),
        min_value: -24.0,
        max_value: 24.0,
        default_value: 0.0,
        step: 0.1,
        ..Default::default()
    }
}

pub fn is_toggle_param(p: &EffectParamInfo) -> bool {
    p.unit == "toggle"
}

pub fn is_switch_param(p: &EffectParamInfo) -> bool {
    is_toggle_param(p)
}

pub fn is_enum_param(p: &EffectParamInfo) -> bool {
    (p.unit == "enum" || !p.labels.is_empty()) && !is_switch_param(p)
}

pub fn wants_picker(p: &EffectParamInfo) -> bool {
    p.control == "picker"
}

/// An enum of short choices with an order, such as a count: a plain dropdown and not a knob.
pub fn wants_dropdown(p: &EffectParamInfo) -> bool {
    p.control == "dropdown"
}

/// Whether a parameter's condition holds, and the condition of the parameter it follows: a control
/// that follows a hidden one is hidden too (`paramVisibility.ts`).
pub fn is_param_visible(p: &EffectParamInfo, node: &GraphNode, effect: Option<&EffectTypeInfo>) -> bool {
    let mut at = p;

    for _ in 0..=effect.map_or(0, |e| e.parameters.len()) {
        if at.visible_when_key.is_empty() || at.visible_when_values.is_empty() {
            return true;
        }

        let controlling = effect.and_then(|e| e.find_param(&at.visible_when_key));
        let default_v = controlling.map(|d| d.default_value).unwrap_or(0.0);
        let cur = node.param(&at.visible_when_key, default_v).round() as i32;

        if !at.visible_when_values.contains(&cur) {
            return false;
        }

        match controlling {
            Some(next) => at = next,
            None => return true,
        }
    }

    true
}

pub fn norm_from_value(p: &EffectParamInfo, value: f64) -> f64 {
    let min = p.min_value;
    let max = p.max_value;

    if (max - min).abs() < 1e-12 {
        return 0.0;
    }

    let clamped = value.clamp(min, max);

    if p.log_taper && min > 0.0 && max > min {
        ((clamped / min).ln() / (max / min).ln()).clamp(0.0, 1.0)
    } else {
        ((clamped - min) / (max - min)).clamp(0.0, 1.0)
    }
}

pub fn value_from_norm(p: &EffectParamInfo, norm: f64) -> f64 {
    let t = norm.clamp(0.0, 1.0);
    let min = p.min_value;
    let max = p.max_value;
    let mut v = if p.log_taper && min > 0.0 && max > min {
        min * (max / min).powf(t)
    } else {
        min + (max - min) * t
    };

    if p.step > 0.0 {
        v = min + ((v - min) / p.step).round() * p.step;
    } else if is_enum_param(p) {
        v = min + (v - min).round();
    }

    v.clamp(min, max)
}

fn format_fixed(value: f64, decimals: usize) -> String {
    let s = format!("{value:.decimals$}");

    if s.starts_with('-') && s.chars().skip(1).all(|c| c == '0' || c == '.') {
        s[1..].to_string()
    } else {
        s
    }
}

/// A pan as "L50", "C" or "R25".
pub fn format_pan(value: f64) -> String {
    let pct = (value * 100.0).round() as i32;

    match pct {
        0 => "C".to_string(),
        p if p < 0 => format!("L{}", -p),
        p => format!("R{p}"),
    }
}

/// A parameter's value as its control shows it, the same as the web UI's `knobValueFormatter`
/// and Nano Q's `FormatParamValue` (`core/ui/data/logic-cases.json` holds them together).
pub fn format_param_value(p: &EffectParamInfo, value: f64) -> String {
    if is_switch_param(p) {
        let on = value >= 0.5;
        return if p.labels.len() == 2 {
            p.labels[usize::from(on)].clone()
        } else {
            tr(if on { "common.on2" } else { "common.off" }).to_string()
        };
    }

    if !p.labels.is_empty() {
        let step = if p.step > 0.0 { p.step } else { 1.0 };
        let index = ((value - p.min_value) / step).round();
        let label = if index >= 0.0 {
            p.labels.get(index as usize)
        } else {
            None
        };
        return label.cloned().unwrap_or_else(|| format!("{}", value.round() as i64));
    }

    let unit = if p.unit == "amount" { "" } else { p.unit.as_str() };

    if unit == "pan" {
        return format_pan(value);
    }

    if unit == "blend" {
        let b = (value.clamp(0.0, 1.0) * 100.0).round() as i32;
        return match b {
            0 => "A".to_string(),
            100 => "B".to_string(),
            _ => format!("{}/{b}", 100 - b),
        };
    }

    // Whole steps first, so a stepped count on a log taper (the Dispersal's Stages) reads "64".
    if p.step >= 1.0 && p.step.fract() == 0.0 && (value - value.round()).abs() <= 1e-6 {
        return format!("{}{unit}", format_fixed(value.round(), 0));
    }

    // A log taper runs from 1.25 to 18,000: about three figures, and kHz from 1 kHz up.
    if p.log_taper && p.min_value > 0.0 && p.max_value > p.min_value {
        let size = value.abs();

        if unit == "Hz" && size >= 999.5 {
            let khz = value / 1000.0;
            return format!("{}kHz", format_fixed(khz, if khz.abs() >= 10.0 { 1 } else { 2 }));
        }

        return format!(
            "{}{unit}",
            format_fixed(
                value,
                if size >= 100.0 {
                    0
                } else if size >= 10.0 {
                    1
                } else {
                    2
                }
            )
        );
    }

    format!("{}{unit}", format_fixed(value, 2))
}

/// Strips redundant group prefix ("Low-Mid Gain" inside "Low Mid" -> "Gain").
pub fn name_in_group(name: &str, group: &str) -> String {
    if group.is_empty() || name.len() <= group.len() + 1 {
        return name.to_string();
    }

    let fold = |c: char| if c == '-' { ' ' } else { c.to_ascii_lowercase() };
    let n_chars: Vec<char> = name.chars().collect();
    let g_chars: Vec<char> = group.chars().collect();

    if n_chars.len() <= g_chars.len() + 1 {
        return name.to_string();
    }

    for (a, b) in n_chars.iter().zip(g_chars.iter()) {
        if fold(*a) != fold(*b) {
            return name.to_string();
        }
    }

    if n_chars[g_chars.len()] == ' ' {
        n_chars[g_chars.len() + 1..].iter().collect()
    } else {
        name.to_string()
    }
}

pub fn is_splitter_type(t: &str) -> bool {
    t.eq_ignore_ascii_case(GUID_SPLITTER) || t.eq_ignore_ascii_case("splitter")
}

pub fn is_mixer_type(t: &str) -> bool {
    t.eq_ignore_ascii_case(GUID_MIXER) || t.eq_ignore_ascii_case("mixer")
}

/// Keeps chain undo/redo history and A/B snapshot buffers.
#[derive(Clone, Debug, Default)]
pub struct ChainHistory {
    pub scope_key: String, // "presetId::sceneId"
    pub undo_stack: Vec<SignalGraph>,
    pub redo_stack: Vec<SignalGraph>,
    pub active_slot_b: bool,
    pub slot_a: Option<SignalGraph>,
    pub slot_b: Option<SignalGraph>,
    /// The undo and redo steps of whichever of A and B is not playing.
    pub other_steps: (Vec<SignalGraph>, Vec<SignalGraph>),
    /// The node a knob last moved on, and when: moves on it that follow within
    /// PARAM_COALESCE_MS are one undo step, as the WebView's 320 ms commit debounce makes a drag.
    pub last_param_edit: Option<(String, std::time::Instant)>,
}

/// How long a knob must rest before its next move is a new undo step.
pub const PARAM_COALESCE_MS: u128 = 700;

impl ChainHistory {
    pub fn reset_for(&mut self, scope_key: String) {
        if self.scope_key != scope_key {
            self.scope_key = scope_key;
            self.undo_stack.clear();
            self.redo_stack.clear();
            self.slot_a = None;
            self.slot_b = None;
            self.other_steps = Default::default();
            self.active_slot_b = false;
            self.last_param_edit = None;
        }
    }

    /// Records `graph` before a parameter change on `node_id`, unless it continues the last one.
    pub fn push_param_undo(&mut self, graph: &SignalGraph, node_id: &str) {
        let continues = self
            .last_param_edit
            .as_ref()
            .is_some_and(|(id, at)| id == node_id && at.elapsed().as_millis() < PARAM_COALESCE_MS);

        if !continues {
            self.push_undo(graph.clone());
        }

        self.last_param_edit = Some((node_id.to_string(), std::time::Instant::now()));
    }

    pub fn push_undo(&mut self, graph: SignalGraph) {
        self.last_param_edit = None;
        self.undo_stack.push(graph);

        if self.undo_stack.len() > 32 {
            self.undo_stack.remove(0);
        }

        self.redo_stack.clear();
    }
}

/// Full client state mirror.
pub struct ClientState {
    pub have_state: bool,
    pub theme: String,
    pub zoom: f32,
    pub density: DensityMode,
    pub active_preset_id: String,
    pub loading_preset_id: String,
    pub active_scene_id: String,
    pub active_preset_dirty: bool,
    /// The rigs whose unsaved edits the user let go for a load that has not answered yet.
    pub let_go_edits: Vec<String>,
    /// How many times the engine said it could not do something.
    pub engine_errors: u32,
    pub active_preset_created: bool,
    pub active_preset: Option<Preset>,
    pub preset_list: Vec<PresetSummary>,
    pub favorite_preset_ids: HashSet<String>,
    pub catalog: Vec<EffectTypeInfo>,
    pub resources: HashMap<String, Vec<LibraryResource>>,
    pub global_chain: GlobalChainConfig,
    pub output_muted: bool,
    pub telemetry: TelemetryState,
    pub missing_node_resources: HashSet<String>,
    pub demo_clips: Vec<DemoClip>,
    pub active_demo_clip_id: String,
    pub demo_playing: bool,
    pub demo_repeat: bool,
    pub demo_render_sample_rate: i32,
    pub response_curve: Option<ResponseCurve>,
    pub response_bands_db: Vec<Vec<f64>>,
    pub response_summary: BTreeMap<String, f64>,
    /// The global Pickup Match's curve, and what the engine predicts its designs are built as.
    pub pickup_response: Option<(ResponseCurve, BTreeMap<String, f64>)>,
    pub spectrum_bins: Vec<f64>,
    pub output_spectrum_bins: Vec<f64>,
    pub spectrum_freqs: Vec<f64>,
    pub spectrum_updated_at: Option<std::time::Instant>,
    pub preset_trail: Vec<String>,
    pub preset_trail_pos: usize,
    pub chain_history: ChainHistory,
    pub toast: Option<String>,
    pub toast_at: Option<std::time::Instant>,
    pub simple_cab_match_node_id: String,
    pub pending_open_settings: bool,
    /// The window was closed over unsaved changes, and waits to hear whether it may.
    pub pending_app_close: bool,
    /// The host's saved UI view (`uiViewState` in `state`), until the app has restored from it.
    pub pending_ui_view_state: Option<serde_json::Value>,
    pub pending_dropped_files: Vec<String>,
    pub preset_saved_seq: u64,
    /// Latest raw `effectPresets` payload from the engine so presets arriving before
    /// `effectCatalog` (or across catalog refreshes) are re-applied cleanly.
    pub cached_effect_presets: Option<serde_json::Value>,
    pub ext: ExtendedState,
}

impl Default for ClientState {
    fn default() -> Self {
        Self {
            have_state: false,
            theme: "dark".to_string(),
            zoom: 1.0,
            density: DensityMode::Auto,
            active_preset_id: String::new(),
            loading_preset_id: String::new(),
            active_scene_id: String::new(),
            active_preset_dirty: false,
            let_go_edits: Vec::new(),
            engine_errors: 0,
            active_preset_created: false,
            active_preset: None,
            preset_list: Vec::new(),
            favorite_preset_ids: HashSet::new(),
            catalog: Vec::new(),
            resources: HashMap::new(),
            global_chain: GlobalChainConfig::default(),
            output_muted: false,
            telemetry: TelemetryState::default(),
            missing_node_resources: HashSet::new(),
            demo_clips: vec![DemoClip {
                id: "di-riff-01".to_string(),
                name: tr("app.guitarRiff01").to_string(),
            }],
            active_demo_clip_id: "di-riff-01".to_string(),
            demo_playing: false,
            demo_repeat: false,
            demo_render_sample_rate: 0,
            response_curve: None,
            response_bands_db: Vec::new(),
            response_summary: BTreeMap::new(),
            pickup_response: None,
            spectrum_bins: Vec::new(),
            output_spectrum_bins: Vec::new(),
            spectrum_freqs: Vec::new(),
            spectrum_updated_at: None,
            preset_trail: Vec::new(),
            preset_trail_pos: 0,
            chain_history: ChainHistory::default(),
            toast: None,
            toast_at: None,
            simple_cab_match_node_id: String::new(),
            pending_open_settings: false,
            pending_app_close: false,
            pending_ui_view_state: None,
            pending_dropped_files: Vec::new(),
            preset_saved_seq: 0,
            cached_effect_presets: None,
            ext: ExtendedState::default(),
        }
    }
}

impl ClientState {
    /// Whether what plays is a community tone's preview, from its download.
    pub fn is_playing_preview(&self) -> bool {
        self.active_preset_id.starts_with("preview-")
    }

    /// Whether a model or IR is a file the engine staged for the shared tone being previewed. The
    /// library does not have it, nothing is missing, and where it is means nothing to the player.
    pub fn is_preview_file(&self, file_path: &str) -> bool {
        !file_path.is_empty() && self.is_playing_preview()
    }

    pub fn set_toast(&mut self, msg: impl Into<String>) {
        self.toast = Some(msg.into());
        self.toast_at = Some(std::time::Instant::now());
    }

    /// Whether a rig in the mix has unsaved edits, on screen or not.
    pub fn rig_unsaved(&self, preset_id: &str) -> bool {
        if preset_id == self.active_preset_id {
            self.active_preset_dirty
        } else {
            self.ext.mixer.slots.get(preset_id).is_some_and(|x| x.unsaved)
        }
    }

    /// Whether a rig other than the one on screen has unsaved edits.
    pub fn other_rig_unsaved(&self) -> bool {
        let rigs = &self.ext.mixer.active_preset_ids;
        rigs.iter()
            .any(|id| *id != self.active_preset_id && self.rig_unsaved(id))
    }

    /// Whether loading something else would lose unsaved edits.
    pub fn any_rig_unsaved(&self) -> bool {
        (self.active_preset_dirty && self.active_preset.is_some()) || self.other_rig_unsaved()
    }

    /// The user let every unsaved edit go, for a load. The engine still has them until it loads.
    pub fn let_edits_go(&mut self) {
        let mut rigs = self.ext.mixer.active_preset_ids.clone();

        if !rigs.contains(&self.active_preset_id) {
            rigs.push(self.active_preset_id.clone());
        }

        rigs.retain(|id| self.rig_unsaved(id));
        self.mark_rigs(&rigs, false);
        self.let_go_edits = rigs;
    }

    /// The load failed, so the edits let go for it are still there to be asked about.
    pub fn take_back_edits(&mut self) {
        let rigs = std::mem::take(&mut self.let_go_edits);
        self.mark_rigs(&rigs, true);
    }

    fn mark_rigs(&mut self, rigs: &[String], unsaved: bool) {
        for id in rigs {
            if *id == self.active_preset_id {
                self.active_preset_dirty = unsaved;
            } else if let Some(slot) = self.ext.mixer.slots.get_mut(id) {
                slot.unsaved = unsaved;
            }
        }
    }
}

/// Maps any legacy effect alias or retired GUID from `core/protocol/effect-aliases.json`
/// to its canonical EffectGuids UUID. Unknown/composite/custom IDs are returned unchanged.
pub fn canonical_effect_type(raw: &str) -> &str {
    use std::collections::HashMap;
    use std::sync::OnceLock;

    static ALIASES: OnceLock<HashMap<String, String>> = OnceLock::new();
    let map = ALIASES.get_or_init(|| {
        let mut out = HashMap::new();

        if let Ok(doc) =
            serde_json::from_str::<serde_json::Value>(include_str!("../../core/protocol/effect-aliases.json"))
            && let Some(effects) = doc.get("effects").and_then(|v| v.as_object())
        {
            for entry in effects.values() {
                let Some(guid) = entry.get("guid").and_then(|v| v.as_str()) else {
                    continue;
                };

                if let Some(arr) = entry.get("aliases").and_then(|v| v.as_array()) {
                    for a in arr.iter().filter_map(|v| v.as_str()) {
                        out.insert(a.to_ascii_lowercase(), guid.to_string());
                    }
                }

                if let Some(ret) = entry.get("retiredTypes").and_then(|v| v.as_object()) {
                    for v in ret.values().filter_map(|v| v.as_str()) {
                        out.insert(v.to_ascii_lowercase(), guid.to_string());
                    }
                }
            }
        }

        out
    });

    map.get(&raw.to_ascii_lowercase()).map(String::as_str).unwrap_or(raw)
}

impl ClientState {
    pub fn find_effect_type(&self, t: &str) -> Option<&EffectTypeInfo> {
        let canon = canonical_effect_type(t);
        self.catalog
            .iter()
            .find(|e| e.effect_type.eq_ignore_ascii_case(canon) || e.effect_type.eq_ignore_ascii_case(t))
    }

    /// The kind of effect a node is: what the preset files it under, else its type's.
    pub fn node_category<'a>(&'a self, node: &'a GraphNode) -> &'a str {
        if node.category.is_empty() {
            self.find_effect_type(&node.node_type)
                .map_or("", |info| info.category.as_str())
        } else {
            &node.category
        }
    }

    pub fn find_preset_summary(&self, id: &str) -> Option<&PresetSummary> {
        self.preset_list.iter().find(|p| p.id == id)
    }

    /// The shared preset source filter (presets.sourceFilter: "all", "user" or "factory"), as the
    /// WebView chooser, Your Presets and Nano Q keep it; "factory" only while factory packs are on.
    pub fn preset_source_filter(&self) -> &'static str {
        match self
            .ext
            .setting_str(
                app_config::PRESETS_SOURCE_FILTER,
                app_config::PRESETS_SOURCE_FILTER_DEFAULT,
            )
            .trim()
            .to_lowercase()
            .as_str()
        {
            "user" => "user",
            "factory" => "factory",
            _ => "all",
        }
    }

    /// Whether a preset passes the source filter.
    pub fn preset_passes_source(&self, p: &PresetSummary) -> bool {
        let factory = p.source == "factory";

        match self.preset_source_filter() {
            "user" => !factory,
            "factory" => factory,
            _ => true,
        }
    }

    pub fn find_library_resource(&self, res_type: &str, id: &str) -> Option<&LibraryResource> {
        if id.is_empty() {
            return None;
        }

        fn search_list<'a>(list: &'a [LibraryResource], id: &str) -> Option<&'a LibraryResource> {
            if let Some(r) = list.iter().find(|r| r.id == id) {
                return Some(r);
            }

            if let Some(idx) = id.rfind("__") {
                let suffix = &id[idx + 2..];
                let tail = format!("__{suffix}");
                return list.iter().find(|r| r.id == suffix || r.id.ends_with(&tail));
            }

            None
        }

        if let Some(list) = self.resources.get(res_type)
            && let Some(found) = search_list(list, id)
        {
            return Some(found);
        }

        for list in self.resources.values() {
            if let Some(found) = search_list(list, id) {
                return Some(found);
            }
        }

        None
    }

    pub fn preset_title(&self) -> String {
        if let Some(p) = &self.active_preset
            && !p.name.is_empty()
        {
            return p.name.clone();
        }

        if let Some(s) = self.find_preset_summary(&self.active_preset_id) {
            return s.name.clone();
        }

        tr("common.untitledPreset").to_string()
    }

    pub fn node_display_name(&self, node: &GraphNode) -> String {
        if node.id == INPUT_NODE_ID {
            return tr("common.input").to_string();
        }

        if node.id == OUTPUT_NODE_ID {
            return tr("common.output").to_string();
        }

        // User-given custom title comes first (matches NodeLabels.cpp).
        let title = node.title.trim();

        if !title.is_empty() {
            return title.to_string();
        }

        self.node_automatic_name(node)
    }

    /// The name a node shows when the user has not given it one.
    pub fn node_automatic_name(&self, node: &GraphNode) -> String {
        let id_in = |key: &str| node.config.get(key).filter(|id| !id.is_empty());
        let blend = id_in("blendId").and_then(|id| self.ext.blends.iter().find(|b| b.id == *id));

        if let Some(blend) = blend.filter(|b| !b.name.is_empty()) {
            return blend.name.clone();
        }

        let custom = id_in("customEffectId").and_then(|id| self.ext.custom_effects.iter().find(|c| c.id == *id));

        if let Some(custom) = custom.filter(|c| !c.name.is_empty()) {
            return custom.name.clone();
        }

        // Resource-backed nodes (NAM amp/pedal, IR cab) show loaded model/IR name(s).
        let type_info = self.find_effect_type(&node.node_type);

        if type_info.is_none_or(|t| t.requires_resource) {
            let mut names = Vec::new();
            let count = node.resources.len().max(if node.resource.is_some() { 1 } else { 0 });

            for i in 0..count {
                if let Some(res) = node.resource_at(i) {
                    if !res.resource_id.is_empty()
                        && let Some(lib) = self.find_library_resource(&res.resource_type, &res.resource_id)
                        && !lib.name.is_empty()
                    {
                        names.push(lib.name.clone());
                        continue;
                    }

                    if !res.file_path.is_empty()
                        && let Some(stem) = std::path::Path::new(&res.file_path)
                            .file_stem()
                            .and_then(|s| s.to_str())
                    {
                        names.push(stem.to_string());
                        continue;
                    }
                }
            }

            if !names.is_empty() {
                return names.join(" + ");
            }
        }

        let label = node.label.trim();

        if !label.is_empty() {
            return label.to_string();
        }

        if node.node_type.eq_ignore_ascii_case(GUID_SPLITTER) {
            return tr("common.split").to_string();
        }

        if node.node_type.eq_ignore_ascii_case(GUID_MIXER) {
            return tr("common.mix").to_string();
        }

        if let Some(info) = type_info
            && !info.name.is_empty()
        {
            return info.name.clone();
        }

        node.id.clone()
    }

    pub fn node_subtitle(&self, node: &GraphNode) -> String {
        if node.id == INPUT_NODE_ID || node.id == OUTPUT_NODE_ID {
            return String::new();
        }

        // When a user manually renamed a resource-backed node, show the loaded resource name as subtitle
        if !node.title.trim().is_empty()
            && let Some(res) = node.resource_at(0)
        {
            if !res.resource_id.is_empty() {
                if let Some(lib) = self.find_library_resource(&res.resource_type, &res.resource_id)
                    && !lib.name.is_empty()
                    && !lib.name.eq_ignore_ascii_case(node.title.trim())
                {
                    return lib.name.clone();
                }
            } else if !res.file_path.is_empty()
                && let Some(stem) = std::path::Path::new(&res.file_path)
                    .file_stem()
                    .and_then(|s| s.to_str())
                && !stem.eq_ignore_ascii_case(node.title.trim())
            {
                return stem.to_string();
            }
        }

        if let Some(info) = self.find_effect_type(&node.node_type) {
            let disp = self.node_display_name(node);

            if !disp.eq_ignore_ascii_case(&info.name) {
                return info.name.clone();
            }
        }

        String::new()
    }

    /// "A2", "A1", "Custom" or "": the architecture of the node's model. The library holds the
    /// "A1"/"A2" read from the file or the "1"/"2" TONE3000 gives; a file's own name for it, such
    /// as "WaveNet", says neither (`NodeArchitectureBadge` in the engine's NodeLabels.cpp).
    pub fn node_arch_badge(&self, node: &GraphNode) -> String {
        let Some(lib) = node
            .resource_at(0)
            .and_then(|res| self.find_library_resource(&res.resource_type, &res.resource_id))
        else {
            return String::new();
        };

        [&lib.architecture_version, &lib.architecture]
            .into_iter()
            .find_map(|raw| match raw.trim().to_lowercase().as_str() {
                "1" | "a1" => Some("A1"),
                "2" | "a2" => Some("A2"),
                "custom" => Some(crate::i18n::tr("common.custom")),
                _ => None,
            })
            .unwrap_or_default()
            .to_string()
    }
}

#[cfg(test)]
mod arch_badge_tests {
    use super::*;

    #[test]
    fn a_model_from_tone3000_shows_a2_as_one_read_from_its_file_does() {
        let badge = |version: &str, architecture: &str| {
            let mut state = ClientState::default();
            state.resources.entry("nam".into()).or_default().push(LibraryResource {
                id: "amp".into(),
                resource_type: "nam".into(),
                architecture_version: version.into(),
                architecture: architecture.into(),
                ..Default::default()
            });
            let mut node = GraphNode::default();
            node.resources.push(ResourceRef {
                resource_type: "nam".into(),
                resource_id: "amp".into(),
                ..Default::default()
            });
            state.node_arch_badge(&node)
        };
        assert_eq!(badge("2", "WaveNet"), "A2");
        assert_eq!(badge("A2", "SlimmableContainer"), "A2");
        assert_eq!(badge("1", ""), "A1");
        assert_eq!(badge("", "2"), "A2");
        assert_eq!(badge("custom", ""), "Custom");
        assert_eq!(badge("", "WaveNet"), "", "the file's own name is no badge");
    }
}

#[cfg(test)]
mod chain_history_tests {
    use super::*;

    #[test]
    fn a_knob_drag_is_one_undo_step_and_another_node_starts_a_new_one() {
        let mut h = ChainHistory::default();
        let g = SignalGraph::default();
        h.push_param_undo(&g, "amp");
        h.push_param_undo(&g, "amp");
        h.push_param_undo(&g, "amp");
        assert_eq!(h.undo_stack.len(), 1);
        h.push_param_undo(&g, "delay");
        assert_eq!(h.undo_stack.len(), 2);
        // A rest longer than the window, or any other edit in between, ends the step.
        h.last_param_edit = Some((
            "delay".into(),
            std::time::Instant::now() - std::time::Duration::from_millis(PARAM_COALESCE_MS as u64 + 50),
        ));
        h.push_param_undo(&g, "delay");
        assert_eq!(h.undo_stack.len(), 3);
        h.push_undo(g.clone());
        h.push_param_undo(&g, "delay");
        assert_eq!(h.undo_stack.len(), 5);
    }
}

use super::*;

// ── Input Levelling, Input Mode, Gate Learn, IR Alignment, DSP Perf, Analyzer ──
#[derive(Clone, Debug, Default)]
pub struct InputLevellingProfile {
    pub id: String,
    pub name: String,
    pub description: String,
    pub trim_db: f64,
    pub peak_dbfs: Option<f64>,
}

#[derive(Clone, Debug)]
pub struct InputLevellingState {
    pub profiles: Vec<InputLevellingProfile>,
    pub active_id: String,
    pub training_active: bool,
    pub target_peak_dbfs: f64,
    pub live_peak_dbfs: f64,
    pub captured_peak_dbfs: f64,
    pub recommended_trim_db: f64,
    pub clipped: bool,
    /// Set by `inputLevellingSaved` (`ok: true`) so `poll_engine` closes the training modal only on confirmed save.
    pub save_succeeded: bool,
}

impl Default for InputLevellingState {
    fn default() -> Self {
        Self {
            profiles: Vec::new(),
            active_id: String::new(),
            training_active: false,
            target_peak_dbfs: -12.0,
            live_peak_dbfs: -120.0,
            captured_peak_dbfs: -120.0,
            recommended_trim_db: 0.0,
            clipped: false,
            save_succeeded: false,
        }
    }
}

/// A mode as the engine lists it (`core/src/controller/InputModePresentation.h`).
#[derive(Clone, Debug, Default)]
pub struct InputModeOption {
    pub mode: String,
    pub icon: String,
    pub name: String,
    pub description: String,
    /// Why it cannot be had with this input and output; empty when it can.
    pub unavailable: String,
}

/// The input mode control as `inputModeChanged` describes it, in the engine's words.
#[derive(Clone, Debug)]
pub struct InputModeState {
    pub mode: String, // "mono1"|"mono2"|"monoSum"|"stereo"|"dualMono"
    pub effective_mode: String,
    pub host_controlled: bool,
    pub input_channels: i32,
    pub dual_mono_shared: i32,
    pub options: Vec<InputModeOption>,
    /// The listed mode that is ticked: in a DAW anything but dual mono is "as the track is".
    pub shown_mode: String,
    /// What runs, when that is not what the ticked mode would run; else empty.
    pub fallback: String,
    pub note: String,
}

impl InputModeState {
    pub fn shown(&self) -> Option<&InputModeOption> {
        self.options.iter().find(|o| o.mode == self.shown_mode)
    }

    /// In dual mono, the hosted plugins that still hear both inputs.
    pub fn shares_plugins(&self) -> bool {
        self.effective_mode == "dualMono" && self.dual_mono_shared > 0
    }

    /// Ticks a mode at once; the engine's answer brings the rest.
    pub fn choose(&mut self, mode: &str) {
        self.mode = mode.to_string();

        if self.options.iter().any(|o| o.mode == mode) {
            self.shown_mode = mode.to_string();
        }
    }
}

impl Default for InputModeState {
    fn default() -> Self {
        Self {
            mode: "mono1".to_string(),
            effective_mode: "mono".to_string(),
            host_controlled: false,
            input_channels: 2,
            dual_mono_shared: 0,
            options: Vec::new(),
            shown_mode: "mono1".to_string(),
            fallback: String::new(),
            note: String::new(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct OtherInputHintState {
    pub suggested_mode: Option<String>, // "mono1" | "mono2"
    pub source_mode: String,
    pub active_channel: i32,
    pub selected_channel: i32,
    pub shown_at: Option<Instant>,
    pub dismissed_pair: Option<String>,
    pub hovered: bool,
}

#[derive(Clone, Debug, Default)]
pub struct FolderRoot {
    pub id: String,
    pub label: String,
    pub path: String,
    /// Cached existence check populated when folder roots are loaded/added so `view()` never
    /// performs synchronous disk I/O per frame.
    pub exists: bool,
}

#[derive(Clone, Debug, Default)]
pub struct LocalIndexEntry {
    pub name: String,
    pub display_name: String,
    pub path: String,
    pub resource_type: String,
    pub category: String,
    pub tags: Vec<String>,
    pub size_bytes: u64,
    pub index_entry_id: String,
    pub content_hash: String,
    pub index_status: String,
    pub already_in_library: bool,
    pub library_id: String,
    pub architecture: String,
    pub architecture_version: String,
    pub creator: String,
    pub gear: String,
}

#[derive(Clone, Debug, Default)]
pub struct LocalIndexState {
    pub total_entries: usize,
    pub present_locations: usize,
    pub offline_locations: usize,
    pub missing_locations: usize,
    pub duplicate_entries: usize,
    pub running: bool,
    pub all_facet_total: usize,
    pub active_request_id: String,
    pub loading: bool,
    pub query_total: usize,
    pub has_more: bool,
    pub offset: usize,
    pub items: Vec<LocalIndexEntry>,
    pub tag_counts: Vec<(String, usize)>,
    pub last_query_sig: String,
}

#[derive(Clone, Debug, Default)]
pub struct GateLearnState {
    pub scope: String,
    pub node_id: String,
    pub state: String, // ""|"listening"|"done"|"failed"|"cancelled"
    pub progress: f64,
    pub level_db: f64,
    pub noise_floor_db: f64,
    pub spread_db: f64,
    pub threshold_db: f64,
    pub reason: String,
    pub bands_floor_db: Vec<f64>,
    pub bands_level_db: Vec<f64>,
    pub bands_threshold_db: Vec<f64>,
}

#[derive(Clone, Debug, Default)]
pub struct IrAlignmentData {
    pub node_id: String,
    /// Why the engine could not analyse the pair, if it could not.
    pub error: String,
    pub sample_rate: f64,
    pub waveform_a: Vec<f32>,
    pub waveform_b: Vec<f32>,
    pub aligned_offset_ms: f64,
    pub invert_b: bool,
    pub match_score: f64,
    pub onset_a_ms: f64,
    pub onset_b_ms: f64,
    pub match_by_offset: Vec<f32>,
    pub summed_freqs: Vec<f64>,
    pub summed_db: Vec<f64>,
    pub unrelated_db: Vec<f64>,
}

#[derive(Clone, Debug, Default)]
pub struct LoudnessReading {
    pub momentary: Option<f64>,
    pub short_term: Option<f64>,
    pub integrated: Option<f64>,
    pub integrated_seconds: f64,
}

impl LoudnessReading {
    pub fn fmt_lufs(v: Option<f64>) -> String {
        match v {
            Some(x) if x.is_finite() && x > -119.5 => tr_args("common.lufs", &[("value", &format!("{:.1}", x))]),
            _ => "—".to_string(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct DspPerfState {
    pub total_processing_us: f64,
    pub real_time_us: f64,
    pub dsp_load_percent: f64,
    pub peak_dsp_load_percent: f64,
    pub total_latency_samples: i32,
    pub sample_rate: f64,
    pub block_size: i32,
    pub node_times_us: HashMap<String, f64>,
    pub node_latency_samples: HashMap<String, i32>,
    pub load_history: Vec<f32>,
    pub output_loudness: LoudnessReading,
    pub node_loudness: LoudnessReading,
    pub clip_counts: HashMap<String, u32>,
    pub input_raw_peak_10s: f64,
    /// Structured `sldRoster` entries `(scope, preset_id, node_id)` in engine-reported order.
    pub sld_roster: Vec<(String, String, String)>,
    /// 10-second rolling peak hold per scoped node key (`owner::node_id`).
    pub node_peak_10s: HashMap<String, (f64, std::time::Instant)>,
    pub signal_test_result: String,
    pub signal_test_passed: bool,
}

#[derive(Clone, Debug, Default)]
pub struct AnalyzerState {
    pub node_id: String,
    pub peak_dbfs: f64,
    pub rms_dbfs: f64,
    pub peak_percent: f64,
    pub rms_percent: f64,
    pub rms_dbu: f64,
    pub rms_dbv: f64,
    pub rms_volts: f64,
    pub momentary_lufs: f64,
    pub short_term_lufs: f64,
    pub integrated_lufs: f64,
    pub active_channels: i32,
    pub stereo: bool,
    pub loudness_valid: bool,
    pub bark_bands: Vec<f32>,
    pub spectrogram_rows: Vec<Vec<f32>>, // rolling waterfall
    pub spectrogram_range: [f64; 4],     // [minDb, maxDb, minHz, maxHz]
    pub bark_range: [f64; 4],
}

#[derive(Clone, Debug, Default)]
pub struct SpatialState {
    pub node_id: String,
    pub azimuth: f64,
    pub elevation: f64,
    pub distance: f64,
    pub itd_us: f64,
    pub ild_db: f64,
    pub moving: bool,
    pub trail: Vec<(f32, f32)>,
}

// ── Automation & MIDI ──────────────────────────────────────────────────────────
#[derive(Clone, Debug, Default)]
pub struct AutomationSlot {
    pub slot_id: String,
    pub label: String,
    pub address: String,
    pub preset_id: String,
    pub node_selector: String,
    pub is_default: bool,
    pub midi_desc: String,
    pub midi_event_type: i32,
    pub midi_channel: i32,
    pub midi_controller: i32,
    pub midi_mode: i32,
    pub key_desc: String,
    /// Every key the slot's keyMap holds, to decide which presses go to the engine.
    pub key_map_keys: Vec<String>,
    pub value: f64,
}

#[derive(Clone, Debug, Default)]
pub struct AutomationRegistryItem {
    pub address: String,
    pub label: String,
    pub unit: String,
    pub min: f64,
    pub max: f64,
    pub is_stepped: bool,
    pub is_trigger: bool,
}

#[derive(Clone, Debug, Default)]
pub struct MidiLogEntry {
    pub timestamp: String,
    pub midi_type: String,
    pub channel: i32,
    pub data1: i32,
    pub data2: i32,
}

#[derive(Clone, Debug, Default)]
pub struct AutomationState {
    pub slots: Vec<AutomationSlot>,
    pub registry: Vec<AutomationRegistryItem>,
    pub midi_learn_slot_id: String,
    pub key_learn_slot_id: String,
    pub midi_log_enabled: bool,
    pub midi_log: Vec<MidiLogEntry>,
}

// ── Collections: Blends, Composites, Custom WASM Effects, Layout Images ───────
#[derive(Clone, Debug, Default)]
pub struct BlendModelMapping {
    pub resource_id: String,
    pub name: String,
    pub parameter_id: String,
    pub parameter_value: f64,
    pub parameters: BTreeMap<String, f64>,
    pub level_trim_db: f64,
}

#[derive(Clone, Debug, Default)]
pub struct BlendDefinition {
    pub id: String,
    pub name: String,
    pub category: String,
    pub mode: String, // "interpolate" | "snap"
    pub axis: String, // "params" | "sweep"
    pub factory: bool,
    pub parameters: Vec<String>,
    pub models: Vec<String>,
    pub tone_group_id: String,
    pub tone_group_title: String,
    pub model_mappings: Vec<BlendModelMapping>,
}

#[derive(Clone, Debug, Default)]
pub struct CompositeExposedParam {
    pub param_id: String,
    pub display_name: String,
    pub node_id: String,
    pub node_param_key: String,
    pub min_value: Option<f64>,
    pub max_value: Option<f64>,
    pub default_value: Option<f64>,
    pub unit: String,
    pub curve: String, // "linear" | "log" | "exp"
}

#[derive(Clone, Debug, Default)]
pub struct CompositeExposedResource {
    pub resource_id: String,
    pub display_name: String,
    pub node_id: String,
    pub resource_type: String,
    pub resource_index: i32,
    pub allow_browse_file: bool,
}

#[derive(Clone, Debug, Default)]
pub struct CompositeDefinition {
    pub id: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub author: String,
    pub tags: Vec<String>,
    pub exposed_params: Vec<CompositeExposedParam>,
    pub exposed_resources: Vec<CompositeExposedResource>,
    pub node_count: usize,
    pub child_composite_ids: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct CustomEffectEntry {
    pub id: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub origin: String,
    pub wasm_resource_id: String,
    /// The module's library type (moduleResourceType, normally "wasm").
    pub module_resource_type: String,
    pub base_effect_type: String,
    /// The entry's saved knob values (defaultParams), sent as the new node's params.
    pub default_params: serde_json::Map<String, serde_json::Value>,
    pub tags: Vec<String>,
    pub descriptor_summary: String,
}

#[derive(Clone, Debug, Default)]
pub struct LayoutImageRef {
    pub id: String,
    pub file_name: String,
    pub url: String,
    pub category: String,
    pub factory: bool,
    pub license: String,
    pub credit: String,
}

#[derive(Clone, Debug, Default)]
pub struct SimpleCabMatchResult {
    pub resource_id: String,
    pub rms_error_db: f64,
    pub params: BTreeMap<String, f64>,
    pub error: String,
}

// ── Community Tone Sharing, Tone3000 & Backing Track Search ────────────────────
#[derive(Clone, Debug, Default)]
pub struct ToneSharingUser {
    pub id: String,
    pub email: String,
    pub display_name: String,
    pub handle: String,
    pub bio: String,
}

#[derive(Clone, Debug, Default)]
pub struct CommunityPackItem {
    pub item_id: String,
    pub title: String,
    pub kind: String,
    pub sort_order: i32,
    pub description: String,
    pub tags: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct CommunityPackDetail {
    pub id: String,
    pub title: String,
    pub description: String,
    pub creator_name: String,
    pub thumbnail_url: String,
    pub preset_count: usize,
    pub items: Vec<CommunityPackItem>,
    pub loading: bool,
    pub error: String,
}

#[derive(Clone, Debug, Default)]
pub struct ToneSharingPublishState {
    pub preset_id: String,
    pub title: String,
    pub description: String,
    pub tags: Vec<String>,
    pub step: String, // "" | "building" | "uploading" | "publishing" | "done" | "error"
    pub error: String,
    pub public_b64: String,
    pub private_b64: String,
    pub public_asset_id: String,
    pub private_asset_id: String,
    pub published_item_id: String,
    /// The user's pack to add the item to once it is published ("" for none).
    pub pack_id: String,
}
#[derive(Clone, Debug, Default)]
pub struct CommunityItem {
    pub id: String,
    pub kind: String, // "preset" | "pack"
    pub item_type: String,
    pub title: String,
    pub description: String,
    pub creator_name: String,
    pub creator_handle: String,
    pub creator_avatar_url: String,
    pub creator_bio: String,
    pub downloads: i64,
    pub favorites: i64,
    pub rating: f64,
    pub rating_count: i64,
    pub tags: Vec<String>,
    pub thumbnail_url: String,
    pub archive_url: String,
    pub installed: bool,
    pub preset_count: usize,
    pub moderation_status: String,
    pub moderation_note: String,
    pub featured: bool,
}

#[derive(Clone, Debug, Default)]
pub struct CommunityItemDetailData {
    pub item_id: String,
    pub loading: bool,
    pub error: String,
    pub preset: Option<crate::model::Preset>,
    pub resource_names: HashMap<String, String>,
    pub blend_names: HashMap<String, String>,
    pub bundled_resource_ids: HashSet<String>,
    pub remote_resource_names: HashMap<String, String>,
}

#[derive(Clone, Debug, Default)]
pub struct Tone3000Creator {
    pub username: String,
    pub name: String,
    pub avatar_url: String,
    pub bio: String,
    pub verified: bool,
    pub tones_count: i64,
    pub downloads_count: i64,
}

#[derive(Clone, Debug, Default)]
pub struct Tone3000Tone {
    pub id: String,
    pub title: String,
    pub creator: String,
    pub creator_name: String,
    pub creator_avatar_url: String,
    pub creator_verified: bool,
    pub gear: String,
    pub category: String,
    pub format: String, // "nam" | "ir"
    pub platform: String,
    pub downloads: i64,
    pub favorites: i64,
    pub models_count: usize,
    pub irs_count: usize,
    pub thumbnail_url: String,
    pub description: String,
    pub license: String,
    pub architecture: String,
    pub published_at: String,
    pub url: String,
    pub tags: Vec<String>,
    pub makes: Vec<String>,
    pub models: Vec<Tone3000Model>,
}

#[derive(Clone, Debug, Default)]
pub struct Tone3000SimilarModel {
    pub model_id: String,
    pub model_name: String,
    pub download_url: String,
    pub size_label: String,
    pub architecture: String,
    pub tone: Tone3000Tone,
    pub score: f64,
}

#[derive(Clone, Debug, Default)]
pub struct CompositeEditState {
    pub active: bool,
    pub composite_id: String,
    pub name: String,
    pub dirty: bool,
    pub tab: usize, // 0=Chain, 1=Properties
}

#[derive(Clone, Debug, Default)]
pub struct Tone3000Model {
    pub id: String,
    pub name: String,
    pub download_url: String,
    pub size_label: String,
    pub architecture: String,
}

#[derive(Clone, Debug, Default)]
pub struct BackingTrackVideo {
    pub video_id: String,
    pub title: String,
    pub channel: String,
    pub thumbnail_url: String,
}

// ── App Settings & Feature Flags ───────────────────────────────────────────────
#[derive(Clone, Debug)]
pub struct AppInfoState {
    pub version: String,
    pub os: String,
    pub cpu: String,
    pub data_folder: String,
    pub update_available_version: String,
    pub update_notes: String,
    pub update_url: String,
    pub update_checked: bool,
    pub update_checking: bool,
    pub update_error: String,
}

impl Default for AppInfoState {
    fn default() -> Self {
        Self {
            version: "dev".to_string(),
            os: std::env::consts::OS.to_string(),
            cpu: std::env::consts::ARCH.to_string(),
            data_folder: String::new(),
            update_available_version: String::new(),
            update_notes: String::new(),
            update_url: String::new(),
            update_checked: false,
            update_checking: false,
            update_error: String::new(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Tone3000OAuthState {
    pub status: String, // "disconnected"|"pending"|"connected"
    pub username: String,
    pub auth_url: String,
    pub error: String,
}

#[derive(Clone, Debug, Default)]
pub struct PresetLevelMeasurement {
    pub request_id: String,
    pub preset_id: String,
    pub scene_id: String,
    pub loading: bool,
    pub integrated_lufs: Option<f64>,
    pub peak_dbfs: Option<f64>,
    pub rms_dbfs: Option<f64>,
    pub duration_seconds: f64,
    pub error: String,
}

#[derive(Clone, Debug, Default)]
pub struct PresetArchiveSessionState {
    pub active: bool,
    pub archive_name: String,
    pub archive_key: String,
    pub preset_count: usize,
}

#[derive(Clone, Debug, Default)]
pub struct PendingBlendImport {
    pub title: String,
    pub category: String,
    pub expected_req_ids: HashSet<String>,
    pub imported_model_ids: Vec<String>,
    pub ready: bool,
}

#[derive(Clone, Debug, Default)]
pub struct OutputStatusSmoothed {
    pub peak_db: f64,
    pub rms_db: f64,
    pub dsp_load_percent: f64,
    pub peak_dsp_load_percent: f64,
    pub total_processing_us: f64,
    pub total_latency_samples: i32,
    pub sample_rate: f64,
    pub momentary: Option<f64>,
    pub short_term: Option<f64>,
    pub integrated: Option<f64>,
    pub updated_at: Option<Instant>,
}

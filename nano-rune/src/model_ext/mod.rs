mod diagnostics;
mod folder_checks;
mod jam;
mod resources;
#[cfg(test)]
mod tests;
mod tools;
mod tuner;
mod ui_settings;

pub use diagnostics::*;
pub use folder_checks::*;
pub use jam::*;
pub use resources::*;
pub use tools::*;
pub use tuner::*;
pub use ui_settings::*;

use crate::app_config;
use crate::i18n::{tr, tr_args};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::Instant;

// ── Additional Canonical Effect GUIDs (core/src/dsp/EffectGuids.h) ─────────────
pub const GUID_AMP_NAM_BLEND: &str = app_config::effect_guids::AMP_NAM_BLEND;
pub const GUID_PICKUP_MATCH: &str = app_config::effect_guids::PICKUP_MATCH;
pub const GUID_EQ_PITCH_TRACKING: &str = app_config::effect_guids::EQ_PITCH_TRACKING;
pub const GUID_TRANSPOSE_STFT: &str = app_config::effect_guids::TRANSPOSE_STFT;
pub const GUID_TRANSPOSE_HYBRID: &str = app_config::effect_guids::TRANSPOSE_HYBRID;
pub const GUID_DYNAMICS_GATE: &str = app_config::effect_guids::DYNAMICS_GATE;
pub const GUID_MULTIBAND_GATE: &str = app_config::effect_guids::MULTIBAND_GATE;
pub const GUID_MULTIBAND_COMP: &str = app_config::effect_guids::MULTIBAND_COMPRESSOR;
pub const GUID_MULTIBAND_DIST: &str = app_config::effect_guids::MULTIBAND_DISTORTION;
pub const GUID_INPUT_ANALYZER: &str = app_config::effect_guids::INPUT_ANALYZER;
pub const GUID_SPATIAL_3D: &str = app_config::effect_guids::SPATIAL3_D;
pub const GUID_PITCH_SHIFT: &str = app_config::effect_guids::PITCH_SHIFT;
pub const GUID_HARMONIZER: &str = app_config::effect_guids::HARMONIZER;
pub const GUID_PLUGIN_HOST: &str = app_config::effect_guids::PLUGIN_HOST;
pub const GUID_WASM_HOST: &str = app_config::effect_guids::WASM_HOST;

// ── Host Environment & Standalone Audio Device State ───────────────────────────
#[derive(Clone, Debug, Default)]
pub struct EnvironmentState {
    pub standalone: bool,
    pub audio_device_settings: bool,
    pub native_editor: bool,
    pub native_editor_only: bool,
    /// The host can show its editors in tabs (`ui.compareEditors`, a debug setting).
    pub compare_editors: bool,
    /// The languages to offer in Settings, as (code, name).
    pub languages: Vec<(String, String)>,
    pub version: String,
    pub os: String,
    pub cpu: String,
}

#[derive(Clone, Debug, Default)]
pub struct AudioChannelOption {
    pub name: String,
    pub active: bool,
}

#[derive(Clone, Debug, Default)]
pub struct MidiInputOption {
    pub identifier: String,
    pub name: String,
    pub enabled: bool,
}

#[derive(Clone, Debug, Default)]
pub struct MidiOutputOption {
    pub identifier: String,
    pub name: String,
}

#[derive(Clone, Debug, Default)]
pub struct AudioDeviceState {
    pub known: bool,
    pub device_types: Vec<String>,
    pub device_type: String,
    pub separate_io: bool,
    pub input_devices: Vec<String>,
    pub output_devices: Vec<String>,
    pub input_device: String,
    pub output_device: String,
    pub device_open: bool,
    pub input_channels: Vec<AudioChannelOption>,
    pub output_channels: Vec<AudioChannelOption>,
    pub sample_rates: Vec<f64>,
    pub buffer_sizes: Vec<i32>,
    pub sample_rate: f64,
    pub buffer_size: i32,
    pub input_latency: i32,
    pub output_latency: i32,
    pub has_control_panel: bool,
    pub can_mute_input: bool,
    pub input_muted: bool,
    pub feedback_risk: bool,
    pub input_permission: String,
    pub midi_inputs: Vec<MidiInputOption>,
    pub midi_outputs: Vec<MidiOutputOption>,
    pub midi_output: String,
    pub show_midi_output: bool,
    pub input_level_db: f64,
    pub xruns: i32,
    pub sample_rate_hint: String,
    pub buffer_size_hint: String,
}

#[derive(Clone, Debug, Default)]
pub struct MultibandBandState {
    pub low_hz: f64,
    pub high_hz: f64,
    pub gr_db: f64,
    pub level_db: f64,
    pub threshold_db: Option<f64>,
}

// ── Preset Folders, Ratings, Recents ───────────────────────────────────────────
#[derive(Clone, Debug, Default)]
pub struct PresetFolder {
    pub id: String,
    pub name: String,
    pub parent_id: String,
    pub preset_ids: Vec<String>,
    pub children: Vec<PresetFolder>,
}

impl PresetFolder {
    pub fn total_preset_count(&self) -> usize {
        self.preset_ids.len() + self.children.iter().map(|c| c.total_preset_count()).sum::<usize>()
    }

    pub fn collect_all_preset_ids(&self, out: &mut HashSet<String>) {
        for p in &self.preset_ids {
            out.insert(p.clone());
        }

        for c in &self.children {
            c.collect_all_preset_ids(out);
        }
    }
}

// ── Multi-Rig Mixer ────────────────────────────────────────────────────────────
#[derive(Clone, Debug)]
pub struct MixerSlotState {
    pub preset_id: String,
    pub mix: f64,
    pub pan: f64,
    pub muted: bool,
    pub solo: bool,
    pub input_source: String, // "all" | "left" | "right"
    /// The rig has edits that are not saved, on screen or not.
    pub unsaved: bool,
}

impl Default for MixerSlotState {
    fn default() -> Self {
        Self {
            preset_id: String::new(),
            mix: 1.0,
            pan: 0.0,
            muted: false,
            solo: false,
            input_source: "all".to_string(),
            unsaved: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct PendingResourceAssign {
    pub request_id: String,
    pub node_id: String,
    pub resource_type: String,
    pub resource_index: i32,
    pub for_cab_match: bool,
    pub preset_id: String,
}

#[derive(Clone, Debug)]
pub struct CompletedResourceAssign {
    pub node_id: String,
    pub resource_type: String,
    pub resource_id: String,
    pub resource_index: i32,
    pub for_cab_match: bool,
    pub preset_id: String,
}

#[derive(Clone, Debug, Default)]
pub struct CompositePresetSummary {
    pub id: String,
    pub name: String,
    pub description: String,
    pub tags: Vec<String>,
    pub slot_preset_ids: Vec<String>,
    pub slot_names: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct MultiRigMixerState {
    pub active_preset_ids: Vec<String>,
    pub slots: HashMap<String, MixerSlotState>,
    pub mix_gain_db: f64,
    pub composite_presets: Vec<CompositePresetSummary>,
    pub active_composite_preset_id: String,
    /// Whether this instance runs at full level on a mono output; None until the engine has said.
    pub mono_output_unity: Option<bool>,
}

impl Default for MultiRigMixerState {
    fn default() -> Self {
        Self {
            active_preset_ids: Vec::new(),
            slots: HashMap::new(),
            mix_gain_db: 0.0,
            composite_presets: Vec::new(),
            active_composite_preset_id: String::new(),
            mono_output_unity: None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ExtendedState {
    pub preset_folders: Vec<PresetFolder>,
    pub active_folder_id: String,
    pub preset_ratings: HashMap<String, i32>,
    pub preset_recents: Vec<String>,
    pub environment: EnvironmentState,
    pub audio_device: AudioDeviceState,
    pub multiband_bands: Vec<MultibandBandState>,
    pub hosted_plugin_loading_node: String,
    pub hosted_plugin_errors: HashMap<String, String>,
    pub hosted_plugin_favorites: HashSet<String>,
    pub watch_folders: Vec<String>,
    pub folder_roots: Vec<FolderRoot>,
    pub folder_checks: FolderChecks,
    pub local_index: LocalIndexState,
    pub fx_favorites: Vec<String>,
    pub fx_recents: Vec<String>,
    pub ui_settings: UiSettings,
    pub ui_settings_sent: SentValues,
    pub layout_library: crate::layouts::LayoutLibrary,
    pub other_input_hint: OtherInputHintState,
    pub scale_open_midis: Vec<i32>,
    pub t3k_page: i32,
    pub t3k_total_pages: i32,
    pub t3k_arch: String,
    pub t3k_query_cache: HashMap<String, (Instant, Vec<Tone3000Tone>, i32)>,
    pub community_page: i32,
    pub community_has_more: bool,
    /// The featured packs over the community presets, in the titled rows the service gives them.
    pub community_featured: Vec<(String, Vec<CommunityItem>)>,
    /// The half of a two-part list that arrived first.
    pub community_half: Option<Vec<CommunityItem>>,
    /// Replies for the jobs in `app_state/sharing`.
    pub sharing_replies: Vec<serde_json::Value>,
    pub community_tag_filter: String,
    pub community_item_detail: Option<CommunityItem>,
    pub community_item_detail_data: CommunityItemDetailData,
    pub previewing_community_item_id: String,
    pub composite_edit: CompositeEditState,
    /// What uses the library entry `resource_usage_id`, as last asked.
    pub resource_uses: Vec<ResourceUse>,
    pub resource_usage_id: String,
    /// The content hashes the engine read for files, by path; empty when one could not be read.
    pub file_hashes: std::collections::HashMap<String, String>,
    /// Answers of `lookup_tone3000_hash` and `lookup_tone3000_tone`, by request, until read.
    pub t3k_lookups: std::collections::HashMap<String, T3kLookup>,
    pub visualizer_bg_image: String,
    pub visualizer_bg_fade: f64,
    pub inspected_preset: Option<crate::model::Preset>,
    pub inspected_preset_errors: HashMap<String, String>,
    pub tuner_cent_history: Vec<f64>,
    pub tuner_freq_history: Vec<f64>,
    pub tuner_conf_history: Vec<f64>,
    pub pending_tuner_modal: Option<bool>,
    pub pending_imported_layout: Option<(String, String, serde_json::Value)>,
    pub raw_input_peak_hold: Option<(f64, Instant)>,
    pub preset_validation: Option<(bool, Vec<String>, String)>,
    pub preset_cleanup_report: Vec<String>,
    pub preset_cleanup_cleaned: Option<serde_json::Value>,
    pub pending_open_url: Option<String>,
    pub window_custom_caption: bool,
    pub pending_deep_link: Option<String>,
    pub resource_tag_facets: Vec<(String, i64)>,
    pub resource_tag_merges: Vec<(String, Vec<(String, i64)>)>,
    pub collection_usage: HashMap<String, (bool, i64, Vec<String>)>,
    pub collection_usage_checked: bool,
    /// The next usage reply was asked for by the page, not the user: no toast.
    pub collection_usage_quiet: bool,
    /// The blends as they are stored, for an editor to keep what it does not show.
    pub blend_docs: Vec<serde_json::Value>,
    /// Models chosen for the open blend editor, until it takes them; `None` while it is closed.
    pub blend_picks: Option<Vec<String>>,
    pub mixer: MultiRigMixerState,
    pub tuner: TunerState,
    pub metronome: MetronomeState,
    pub looper: LooperState,
    pub auto_record: AutoRecordState,
    pub practice: PracticeToolState,
    pub riffs: RiffLibraryState,
    pub scale_guide: ScaleGuideState,
    pub setlists: SetlistsState,
    pub input_levelling: InputLevellingState,
    pub input_mode: InputModeState,
    pub gate_learn: GateLearnState,
    pub ir_alignment: IrAlignmentData,
    pub dsp_perf: DspPerfState,
    /// `sldRoster`'s plot ranges; each analyzer's readings are in `analyzers`.
    pub analyzer: AnalyzerState,
    /// Each Signal Analyzer's last `sldA`, by node id.
    pub analyzers: HashMap<String, AnalyzerState>,
    /// By node id.
    pub spatial: HashMap<String, SpatialState>,
    pub automation: AutomationState,
    pub app_settings: BTreeMap<String, serde_json::Value>,
    pub app_info: AppInfoState,
    pub t3k_oauth: Tone3000OAuthState,
    pub resource_favorites: HashSet<String>,
    pub previewing_community_title: String,
    // Remote fetched data
    pub community_items: Vec<CommunityItem>,
    pub community_loading: bool,
    /// The request id of the community list last asked for: a reply to an older one (another
    /// section, page or search) is dropped.
    pub community_request: String,
    pub community_error: String,
    pub community_account_name: String,
    pub community_user: Option<ToneSharingUser>,
    pub community_my_packs: Vec<(String, String)>,
    pub community_pack_detail: Option<CommunityPackDetail>,
    pub community_auth_just_verified: bool,
    pub community_session_expired: bool,
    /// The service has said that the stored session is nobody's.
    pub community_nobody: bool,
    pub community_auth_step: String, // "email" | "code"
    pub community_auth_busy: bool,
    pub community_auth_error: String,
    pub prior_preset_before_preview: String,
    /// The community item (id, title) the engine last reported loaded for preview, while it still
    /// is: a later preview that fails goes back to it.
    pub previewing_community_confirmed: Option<(String, String)>,
    /// A preview stopped before the engine loaded it, as (item id, preset Stop restored): when it
    /// loads after all, that preset is restored again.
    pub preview_cancelled: Option<(String, String)>,
    /// A preset to load at the next poll: the one a late preview replaced.
    pub preview_restore_now: Option<String>,
    pub t3k_preview_active: bool,
    pub t3k_preview_loading: bool,
    pub t3k_preview_node_id: String,
    pub t3k_preview_name: String,
    pub t3k_auth_expired: bool,
    pub t3k_fav_refresh_attempted: bool,
    pub t3k_fav_needs_refresh: bool,
    pub t3k_fav_retry_after_refresh: bool,
    pub t3k_audio_picked_path: Option<String>,
    pub t3k_health_status: String,
    pub blends: Vec<BlendDefinition>,
    pub composites: Vec<CompositeDefinition>,
    pub custom_effects: Vec<CustomEffectEntry>,
    pub layout_images: Vec<LayoutImageRef>,
    /// An image file added for a picker, as (picker, image).
    pub picked_layout_image: Option<(String, String)>,
    /// Result of most recent async layout save (`Ok(layoutId)` / `Err(message)`).
    pub layout_save_status: Option<Result<String, String>>,
    pub simple_cab_match: Option<SimpleCabMatchResult>,
    pub simple_cab_match_preset_id: String,
    /// The Simple Cabinet that waits for the engine, as (node, what it waits for).
    pub cab_busy: Option<(String, CabJob)>,
    pub t3k_tones: Vec<Tone3000Tone>,
    pub t3k_loading: bool,
    /// The TONE3000 list last asked for (its cache key, as `t3k:<mode>:…`): replies to older
    /// requests are cached but not shown.
    pub t3k_request: String,
    pub t3k_error: String,
    pub t3k_selected_tone: Option<Tone3000Tone>,
    pub t3k_tone_stack: Vec<Tone3000Tone>,
    pub t3k_discover_tones: Vec<Tone3000Tone>,
    pub t3k_discover_creators: Vec<Tone3000Creator>,
    pub t3k_discover_loading: bool,
    pub t3k_discover_error: String,
    pub t3k_discover_fetched_at: Option<Instant>,
    pub t3k_creators_failed: bool,
    pub t3k_models_loading_for: String,
    pub t3k_models_pending: HashMap<String, u8>,
    pub t3k_models_arrived_for: Option<String>,
    /// Tones whose models an import or a drop waits for (`ui::tones_t3k::import`).
    pub t3k_models_wanted: HashMap<String, T3kModelsWanted>,
    /// Pages of models to ask for next: tone, list ("all" or "a2") and page.
    pub t3k_model_pages: Vec<(String, String, u32)>,
    /// The two rows under the open tone: more from its creator, and tones like it.
    pub t3k_related: [crate::protocol_ext::t3k_rows::RelatedTones; 2],
    pub t3k_row_cache: HashMap<String, (Instant, Vec<Tone3000Tone>)>,
    pub t3k_favorites_ids: HashSet<String>,
    /// Tones whose favourite is being added or removed: their buttons wait for the reply.
    pub t3k_favorites_pending: HashSet<String>,
    pub t3k_audio_results: Vec<Tone3000SimilarModel>,
    pub t3k_audio_loading: bool,
    pub t3k_audio_req_seq: u64,
    pub t3k_audio_pending_wav: Vec<u8>,
    pub t3k_audio_status: String,
    pub t3k_audio_error: String,
    pub t3k_audio_source_label: String,
    pub t3k_audio_seed_model: Option<(Tone3000Tone, Tone3000Model)>,
    pub t3k_audio_gear: String,
    pub t3k_audio_verified_only: bool,
    /// Decoded remote image responses queued by `protocol_ext::handle_http_response` for `Assets`.
    pub incoming_remote_images: Vec<(String, Option<Vec<u8>>)>,
    /// Missing models already reported this session, as "type:id", so each is raised once.
    pub missing_reported: HashSet<String>,
    /// Missing TONE3000 models the user chose to download, awaiting their tone's model list.
    pub missing_downloads: Vec<MissingResource>,
    /// (model, url) pairs found and waiting for the app to send importRemoteResource.
    pub missing_imports_ready: Vec<(MissingResource, String)>,
    /// Ids sent for import; when one lands the preset's slots are reloaded.
    pub missing_importing: HashSet<String>,
    pub missing_reload_pending: bool,
    /// Resource-picker TONE3000 import pending completion.
    pub pending_resource_assign: Option<PendingResourceAssign>,
    /// Populated once `resourceImported` arrives for `pending_resource_assign`.
    pub completed_resource_assign: Option<CompletedResourceAssign>,
    /// Deferred Community Preset Details demo play: `(item_id, scene_id)` waiting for `presetArchivePreviewed`.
    pub preview_play_demo_pending: Option<(String, String)>,
    /// Consumed by `AppState` once `presetArchivePreviewed` confirms the preview loaded.
    pub preview_play_demo_now: Option<String>,
    /// Set when the engine reports an error while loading a Practice Tool audio file.
    pub practice_load_failed: bool,
    pub backing_tracks: Vec<BackingTrackVideo>,
    pub backing_favorites: Vec<BackingTrackVideo>,
    /// A search was made, or its stored answer used.
    pub backing_asked: bool,
    pub backing_loading: bool,
    pub backing_error: String,
    pub active_backing_track: Option<BackingTrackVideo>,
    pub backing_search_cache_pending: Option<serde_json::Value>,
    pub audio_device_error: String,
    pub preset_level: PresetLevelMeasurement,
    pub preset_archive_session: PresetArchiveSessionState,
    pub output_status_smoothed: OutputStatusSmoothed,
    pub pending_blend_import: Option<PendingBlendImport>,
    pub community_deep_link_filter: String,
}

impl Default for ExtendedState {
    fn default() -> Self {
        Self {
            preset_folders: Vec::new(),
            active_folder_id: String::new(),
            preset_ratings: HashMap::new(),
            preset_recents: Vec::new(),
            environment: EnvironmentState::default(),
            audio_device: AudioDeviceState::default(),
            multiband_bands: Vec::new(),
            hosted_plugin_loading_node: String::new(),
            hosted_plugin_errors: HashMap::new(),
            hosted_plugin_favorites: HashSet::new(),
            watch_folders: Vec::new(),
            folder_roots: Vec::new(),
            folder_checks: FolderChecks::default(),
            local_index: LocalIndexState::default(),
            fx_favorites: Vec::new(),
            fx_recents: Vec::new(),
            ui_settings: UiSettings::default(),
            ui_settings_sent: SentValues::default(),
            layout_library: crate::layouts::LayoutLibrary::default(),
            other_input_hint: OtherInputHintState::default(),
            scale_open_midis: vec![40, 45, 50, 55, 59, 64],
            t3k_page: 1,
            t3k_total_pages: 1,
            t3k_arch: String::new(),
            t3k_query_cache: HashMap::new(),
            community_page: 1,
            community_has_more: false,
            community_featured: Vec::new(),
            community_half: None,
            sharing_replies: Vec::new(),
            community_tag_filter: String::new(),
            community_item_detail: None,
            community_item_detail_data: CommunityItemDetailData::default(),
            previewing_community_item_id: String::new(),
            composite_edit: CompositeEditState::default(),
            resource_uses: Vec::new(),
            resource_usage_id: String::new(),
            file_hashes: std::collections::HashMap::new(),
            t3k_lookups: std::collections::HashMap::new(),
            visualizer_bg_image: String::new(),
            visualizer_bg_fade: 0.30,
            inspected_preset: None,
            inspected_preset_errors: HashMap::new(),
            tuner_cent_history: Vec::new(),
            tuner_freq_history: Vec::new(),
            tuner_conf_history: Vec::new(),
            pending_tuner_modal: None,
            pending_imported_layout: None,
            raw_input_peak_hold: None,
            preset_validation: None,
            preset_cleanup_report: Vec::new(),
            preset_cleanup_cleaned: None,
            pending_open_url: None,
            window_custom_caption: false,
            pending_deep_link: None,
            resource_tag_facets: Vec::new(),
            resource_tag_merges: Vec::new(),
            collection_usage: HashMap::new(),
            collection_usage_checked: false,
            collection_usage_quiet: false,
            blend_docs: Vec::new(),
            blend_picks: None,
            mixer: MultiRigMixerState::default(),
            tuner: TunerState::default(),
            metronome: MetronomeState::default(),
            auto_record: AutoRecordState::default(),
            looper: LooperState::default(),
            practice: PracticeToolState::default(),
            riffs: RiffLibraryState::default(),
            scale_guide: ScaleGuideState::default(),
            setlists: SetlistsState::default(),
            input_levelling: InputLevellingState::default(),
            input_mode: InputModeState::default(),
            gate_learn: GateLearnState::default(),
            ir_alignment: IrAlignmentData::default(),
            dsp_perf: DspPerfState::default(),
            analyzer: AnalyzerState::default(),
            analyzers: HashMap::new(),
            spatial: HashMap::new(),
            automation: AutomationState::default(),
            app_settings: BTreeMap::new(),
            app_info: AppInfoState::default(),
            t3k_oauth: Tone3000OAuthState::default(),
            resource_favorites: HashSet::new(),
            previewing_community_title: String::new(),
            community_items: Vec::new(),
            community_loading: false,
            community_request: String::new(),
            community_error: String::new(),
            community_account_name: String::new(),
            community_user: None,
            community_my_packs: Vec::new(),
            community_pack_detail: None,
            community_auth_just_verified: false,
            community_session_expired: false,
            community_nobody: false,
            community_auth_step: "email".to_string(),
            community_auth_busy: false,
            community_auth_error: String::new(),
            prior_preset_before_preview: String::new(),
            previewing_community_confirmed: None,
            preview_cancelled: None,
            preview_restore_now: None,
            t3k_preview_active: false,
            t3k_preview_loading: false,
            t3k_preview_node_id: String::new(),
            t3k_preview_name: String::new(),
            t3k_auth_expired: false,
            t3k_fav_refresh_attempted: false,
            t3k_fav_needs_refresh: false,
            t3k_fav_retry_after_refresh: false,
            t3k_audio_picked_path: None,
            t3k_health_status: String::new(),
            blends: Vec::new(),
            composites: Vec::new(),
            custom_effects: Vec::new(),
            layout_images: Vec::new(),
            picked_layout_image: None,
            layout_save_status: None,
            simple_cab_match: None,
            simple_cab_match_preset_id: String::new(),
            cab_busy: None,
            t3k_tones: Vec::new(),
            t3k_loading: false,
            t3k_request: String::new(),
            t3k_error: String::new(),
            t3k_selected_tone: None,
            t3k_tone_stack: Vec::new(),
            t3k_discover_tones: Vec::new(),
            t3k_discover_creators: Vec::new(),
            t3k_discover_loading: false,
            t3k_discover_error: String::new(),
            t3k_discover_fetched_at: None,
            t3k_creators_failed: false,
            t3k_models_loading_for: String::new(),
            t3k_models_pending: HashMap::new(),
            t3k_models_arrived_for: None,
            t3k_models_wanted: HashMap::new(),
            t3k_model_pages: Vec::new(),
            t3k_related: Default::default(),
            t3k_row_cache: HashMap::new(),
            t3k_favorites_ids: HashSet::new(),
            t3k_favorites_pending: HashSet::new(),
            t3k_audio_results: Vec::new(),
            t3k_audio_loading: false,
            t3k_audio_req_seq: 0,
            t3k_audio_pending_wav: Vec::new(),
            t3k_audio_status: String::new(),
            t3k_audio_error: String::new(),
            t3k_audio_source_label: String::new(),
            t3k_audio_seed_model: None,
            t3k_audio_gear: "all".to_string(),
            t3k_audio_verified_only: false,
            incoming_remote_images: Vec::new(),
            missing_reported: HashSet::new(),
            missing_downloads: Vec::new(),
            missing_imports_ready: Vec::new(),
            missing_importing: HashSet::new(),
            missing_reload_pending: false,
            pending_resource_assign: None,
            completed_resource_assign: None,
            preview_play_demo_pending: None,
            preview_play_demo_now: None,
            practice_load_failed: false,
            backing_tracks: Vec::new(),
            backing_favorites: Vec::new(),
            backing_asked: false,
            backing_loading: false,
            backing_error: String::new(),
            active_backing_track: None,
            backing_search_cache_pending: None,
            audio_device_error: String::new(),
            preset_level: PresetLevelMeasurement::default(),
            preset_archive_session: PresetArchiveSessionState::default(),
            output_status_smoothed: OutputStatusSmoothed::default(),
            pending_blend_import: None,
            community_deep_link_filter: String::new(),
        }
    }
}

impl ExtendedState {
    pub fn setting_bool(&self, key: &str, default: bool) -> bool {
        self.app_settings.get(key).and_then(|v| v.as_bool()).unwrap_or(default)
    }

    pub fn setting_f64(&self, key: &str, default: f64) -> f64 {
        self.app_settings.get(key).and_then(|v| v.as_f64()).unwrap_or(default)
    }

    pub fn setting_str(&self, key: &str, default: &str) -> String {
        self.app_settings
            .get(key)
            .and_then(|v| v.as_str())
            .unwrap_or(default)
            .to_string()
    }

    /// Whether the controls are sized for fingers: on a phone or tablet, unless the setting says.
    pub fn touch_controls(&self) -> bool {
        match self
            .setting_str(app_config::UI_TOUCH_CONTROLS, app_config::UI_TOUCH_CONTROLS_DEFAULT)
            .as_str()
        {
            "on" => true,
            "off" => false,
            _ => cfg!(any(target_os = "ios", target_os = "android")),
        }
    }

    /// Whether a feature (core/ui/data/features.json) is on: its setting, else the older Advanced
    /// Options switch for the features that followed it, else its default. An id from before the
    /// switches were merged is read as the one that covers it now.
    pub fn feature_enabled(&self, id: &str) -> bool {
        let id = app_config::REPLACED_FEATURES
            .iter()
            .find(|(old, _)| *old == id)
            .map_or(id, |(_, now)| *now);

        let Some(feature) = app_config::FEATURES.iter().find(|f| f.id == id) else {
            return true;
        };

        if let Some(v) = self.app_settings.get(feature.key) {
            if let Some(b) = v.as_bool() {
                return b;
            }

            if let Some(s) = v.as_str() {
                return s == "true";
            }
        }

        if feature.legacy_advanced
            && let Some(adv) = self
                .app_settings
                .get(app_config::UI_ADVANCED_OPTIONS_ENABLED)
                .and_then(|v| v.as_bool())
        {
            return adv;
        }

        feature.core
    }

    pub fn are_advanced_library_features_enabled(&self) -> bool {
        self.feature_enabled("compositeEffects")
            || self.feature_enabled("blendTools")
            || self.feature_enabled("effectLayouts")
    }

    pub fn is_jam_experience_enabled(&self) -> bool {
        self.feature_enabled("jam") || self.feature_enabled("riffLibrary") || self.feature_enabled("practiceTool")
    }
}

impl ExtendedState {
    /// What stops the app being heard or hearing the guitar. Never anything in a plugin.
    pub fn audio_device_problem(&self) -> Option<String> {
        (self.environment.audio_device_settings && self.audio_device.known)
            .then(|| audio_device_alert(&self.audio_device, ""))
            .flatten()
            .map(|(message, _)| message)
    }
}

/// The one thing most worth saying about the audio setup, and the request that fixes it
/// (button label, audioDevice action), as the WebView's audioDeviceAlert decides it.
pub fn audio_device_alert(
    ad: &AudioDeviceState,
    error: &str,
) -> Option<(String, Option<(&'static str, &'static str)>)> {
    if ad.input_permission == "denied" {
        return Some((
            tr("settings.microphoneAccessIsOffSo").into(),
            Some((tr("common.allowAccess"), "requestInputPermission")),
        ));
    }

    if !error.is_empty() {
        return Some((error.to_string(), Some((tr("common.resetDevice"), "resetDevice"))));
    }

    if ad.input_device.is_empty() && ad.output_device.is_empty() {
        return Some((tr("settings.noAudioDeviceIsSelected").into(), None));
    }

    if !ad.device_open {
        return Some((
            tr("settings.theAudioDeviceCouldntBe").into(),
            Some((tr("common.retry"), "resetDevice")),
        ));
    }

    if ad.output_device.is_empty() || !ad.output_channels.iter().any(|c| c.active) {
        return Some((tr("settings.noOutputIsSelectedSo").into(), None));
    }

    if ad.input_device.is_empty() || !ad.input_channels.iter().any(|c| c.active) {
        return Some((tr("settings.noInputIsSelectedSo").into(), None));
    }

    None
}

#![allow(dead_code)]

use crate::assets::{Assets, resolve_ui_asset_root};
use crate::bridge::{EmbeddedHostLink, EngineBridge, EngineTransport};
use crate::model::*;
use crate::protocol::ProtocolClient;
use crate::theme::Theme;
use rune::TextEdit;
use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

#[derive(Clone, Debug)]
pub enum PendingPresetAction {
    LoadPreset(String),
    StepPreset(i32),
    RandomPreset,
    NewPreset(String),
    TrailNav(usize),
    LoadComposite(String),
    SelectSetlistCursor(usize),
}

#[derive(Clone, Debug)]
pub enum ConfirmAction {
    DeletePreset(String),
    DeleteScene(String),
    DeleteRiff(String),
    DeleteFolder(String),
    DeleteLibraryResource(String, String), // (resource_type, resource_id)
    DeleteSetlistBank(String),
    ClearSetlistPad(String, usize),
    ClearLooper,
    LoadLooperProject(String),
    DeleteLooperProject(String),
    DeleteCommunityItem(String),
    DeleteBlend(String),
}

#[derive(Clone, Debug)]
pub struct ConfirmModalState {
    pub title: String,
    pub message: String,
    pub confirm_label: String,
    pub action: ConfirmAction,
}

#[derive(Clone, Debug)]
pub struct KnobValueEdit {
    pub key: String,
    pub edit: TextEdit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EqHandleKind {
    Main,
    QLeft,
    QRight,
}

#[derive(Clone, Debug)]
pub struct EqDragState {
    pub band_idx: usize,
    pub kind: EqHandleKind,
    pub start_x: f32,
    pub start_y: f32,
    pub tooltip: String,
}

/// Top-level application state owned by Rune's `Runtime<AppState>`.
pub struct AppState {
    pub client: ClientState,
    pub proto: ProtocolClient,
    pub assets: Assets,

    // Navigation & responsive layout state
    pub page: Page,
    pub viewport: [f32; 2],
    pub selected_node_id: String,
    pub effect_tab_advanced: bool,
    pub controls_collapsed: bool,
    pub chain_collapsed: bool,
    pub chain_wrap: bool,
    pub chain_icons_mode: bool,
    pub chain_area_height: f32,

    // Popovers, sheets & modals
    pub preset_chooser_open: bool,
    pub preset_chooser_tab: usize, // 0=Presets, 1=Multi-Rig
    pub preset_chooser_folder: String, // ""=All, "__recents__", "__favorites__", or folder id
    pub preset_search: TextEdit,
    pub preset_filter: PresetFilter,
    pub preset_new_folder_name: TextEdit,
    pub new_preset_menu_open: bool,
    pub preset_extra_menu_open: bool,
    pub save_preset_modal_open: bool,
    pub save_preset_as_mode: bool,
    pub save_preset_name: TextEdit,
    pub save_preset_category: TextEdit,
    pub save_preset_desc: TextEdit,
    pub save_preset_tags: TextEdit,
    pub save_preset_selected_tags: HashSet<String>,
    pub save_preset_folder_id: String,
    pub save_preset_folder_open: bool,
    pub save_preset_tab: usize, // 0=Details, 1=Advanced
    pub save_preset_designed_peak: Option<f64>,
    pub pending_preset_action: Option<PendingPresetAction>,
    pub after_save_action: Option<PendingPresetAction>,
    pub editing_knob: Option<KnobValueEdit>,
    pub layout_picker_open: bool,
    pub layout_picker_scope: String, // "effectType"|"preset"|"keyword"
    pub layout_picker_keyword: TextEdit,
    pub confirm_delete_preset_id: Option<String>,
    pub confirm_delete_scene_id: Option<String>,
    pub preset_details_id: Option<String>,
    pub theme_flyout_open: bool,
    pub controls_sheet_open: bool,
    pub options_sheet_open: bool,
    pub global_eq_open: bool,
    pub input_levelling_flyout_open: bool,
    pub input_levelling_tab: usize, // 0=Levelling, 1=Pickup Match
    pub input_levelling_modal_open: bool,
    pub input_levelling_name: TextEdit,
    pub input_mode_flyout_open: bool,
    pub gate_settings_flyout_open: bool,
    pub output_status_flyout_open: bool,
    pub bpm_popover_open: bool,
    pub demo_clip_menu_open: bool,
    pub tuner_modal_open: bool,
    pub metronome_modal_open: bool,
    pub midi_modal_open: bool,
    pub midi_modal_tab: usize, // 0=Mappings, 1=Keyboard, 2=MIDI Log
    pub looper_strip_open: bool,
    pub looper_layers_open: bool,
    pub looper_projects_open: bool,
    pub looper_options_open: bool,
    pub looper_title_edit: TextEdit,
    pub effect_presets_menu_open: bool,
    pub effect_preset_save_name: TextEdit,
    pub effect_dsp_drawer_open: bool,
    pub effect_rename_node_id: Option<String>,
    pub effect_rename_edit: TextEdit,
    pub scene_rename_id: Option<String>,
    pub scene_rename_edit: TextEdit,
    pub ir_slot_drawer_open: bool,
    pub effect_picker: Option<PickerTarget>,
    pub picker_category: String,
    pub picker_search: TextEdit,
    pub resource_picker: Option<ResourcePickerState>,
    pub resource_search: TextEdit,
    pub context_menu: Option<ContextMenuState>,
    pub enum_menu: Option<EnumMenuState>,
    pub midi_learn_menu: Option<(String, String, f32, f32)>, // (slot_id, label, x, y)
    pub chain_mixer_view: bool,

    // Tones panel state
    pub tones_tab: usize, // 0=Community, 1=Your Presets, 2=TONE3000, 3=Library
    pub tones_community_section: usize, // 0=Presets, 1=Packs, 2=Installed, 3=My Content
    pub tones_community_search: TextEdit,
    pub tones_community_list_view: bool,
    pub tones_local_folder: String,
    pub tones_local_search: TextEdit,
    pub tones_local_filter: PresetFilter,
    pub tones_local_sort_rating: bool,
    pub tones_local_setlist_open: bool,
    pub tones_t3k_mode: usize, // 0=Discover, 1=Search, 2=Favourites
    pub tones_t3k_search: TextEdit,
    pub tones_t3k_category: String,
    pub tones_t3k_sort: String,
    pub tones_lib_source: String, // "all"|"library"|"favorites"
    pub tones_lib_kind: String,   // "all"|"nam"|"ir"
    pub tones_lib_search: TextEdit,
    pub tones_lib_arch: String,   // "any"|"A1"|"A2"
    pub tones_lib_sort: String,   // "name"|"modified"|"size"
    pub tones_lib_page: usize,
    pub tones_lib_selected: std::collections::HashSet<String>,
    pub tones_presets_page: usize,
    pub preset_chooser_page: usize,
    pub resource_picker_tab: usize, // 0=Library, 1=Folders/Index
    pub resource_picker_index_sig: String,

    // Jam panel state
    pub jam_section: usize, // 0=Backing Search, 1=Backing Favs, 2=Scale Guide, 3=Riff Library, 4=Practice Tool
    pub jam_backing_search: TextEdit,
    pub jam_practice_tab: usize, // 0=Loops, 1=Tablature, 2=Stems & Beat, 3=Links
    pub jam_practice_link_title: TextEdit,
    pub jam_practice_link_url: TextEdit,
    pub jam_riff_search: TextEdit,
    pub jam_riff_filter: usize, // 0=All, 1=Favourites, 2=Unused
    pub jam_riff_capture_open: bool,
    pub jam_riff_save_title: TextEdit,

    // Setlist / Performance Pads state
    pub setlist_editing_bank: bool,
    pub setlist_bank_name_edit: TextEdit,

    // Settings panel state
    pub settings_tab: usize,      // 0=General, 1=Audio&MIDI, 2=DSP Perf, 3=UI, 4=Collections, 5=Help
    pub settings_perf_subtab: usize, // 0=Diagnostics, 1=Processing, 2=Levels & Switching
    pub settings_ui_subtab: usize,   // 0=Interface, 1=Features
    pub settings_col_subtab: usize,  // 0=Composites, 1=Blends, 2=Layouts
    pub page_before_settings: Page,

    // Drag-to-reorder state on signal chain & scenes
    pub dragging_node_id: Option<String>,
    pub drag_hover_target: Option<String>,
    pub scene_drag_hover: Option<(usize, bool)>,

    // EQ plot measured width & drag state
    pub eq_plot_width: f32,
    pub global_eq_plot_width: f32,
    pub eq_drag_state: Option<EqDragState>,

    // Performance: throttle telemetry-only repaints
    pub last_telemetry_paint: Instant,
    pub last_input_mode_rect: Option<[f32; 4]>,

    // Last node for which we requested a frequency response / IR alignment
    pub last_response_node_id: String,
    pub last_response_sig: String,
    pub last_ir_align_sig: String,
    pub lease_last_renew: Instant,
    pub gate_learn_applied_sig: String,
    pub eq_drag_start: Option<(f32, f32)>,
    pub spatial_drag_start: Option<(f32, f32)>,
    pub enum_picker_search: TextEdit,
    pub enum_picker_group: String,
    pub youtube_api_key_edit: TextEdit,
    pub hosted_plugin_search: TextEdit,
    pub hosted_plugin_favs_only: bool,

    // Full-parity modals & designers
    pub update_modal_open: bool,
    pub ts_auth_modal_open: bool,
    pub ts_auth_email: TextEdit,
    pub ts_auth_code: TextEdit,
    pub ts_publish_modal_open: bool,
    pub ts_publish_title: TextEdit,
    pub ts_publish_desc: TextEdit,
    pub ts_publish_tags: TextEdit,
    pub practice_eq_modal_open: bool,
    pub practice_loop_name: TextEdit,
    pub riff_save_tags: TextEdit,
    pub riff_save_notes: TextEdit,
    pub blend_editor_open: bool,
    pub blend_editor_draft: crate::model_ext::BlendDefinition,
    pub blend_editor_name: TextEdit,
    pub blend_editor_search: TextEdit,
    pub composite_editor_open: bool,
    pub composite_editor_id: String,
    pub composite_editor_name: TextEdit,
    pub composite_editor_category: String,
    pub composite_editor_desc: TextEdit,
    pub composite_editor_params: Vec<crate::model_ext::CompositeExposedParam>,
    pub composite_editor_resources: Vec<crate::model_ext::CompositeExposedResource>,
    pub layout_designer_open: bool,
    pub layout_designer_effect_type: String,
    pub layout_designer_blend_id: String,
    pub layout_designer_id: String,
    pub layout_designer_name: TextEdit,
    pub layout_designer_w: f32,
    pub layout_designer_h: f32,
    pub layout_designer_bg_hex: TextEdit,
    pub layout_designer_bg_image_id: String,
    pub layout_designer_use_default: bool,
    pub layout_designer_controls: Vec<(String, f32, f32, String)>, // (paramKey, x, y, type)
    pub layout_designer_selected_idx: Option<usize>,
    pub wasm_designer_open: bool,
    pub wasm_designer_node_id: String,
    pub wasm_designer_name: TextEdit,
    pub wasm_designer_category: String,
    pub wasm_designer_desc: TextEdit,
    pub midi_add_target_open: bool,
    pub midi_add_target_scope: String, // "global" | "preset"
    pub midi_add_target_search: TextEdit,
    pub setlist_assign_pad: usize,
    pub resource_picker_for_cab_match: bool,

    // Confirmation dialog & Command Palette (Ctrl+K)
    pub confirm_modal: Option<ConfirmModalState>,
    pub command_palette_open: bool,
    pub command_palette_query: TextEdit,
    pub audio_dropdown_open: Option<String>,
    pub looper_layer_rename_id: Option<String>,
    pub looper_layer_rename_edit: TextEdit,
    pub tones_local_tag_filter: String,
    pub tones_local_new_folder: TextEdit,
    pub tones_local_renaming_folder: Option<String>,
    pub tones_local_rename_edit: TextEdit,
    pub tones_lib_tag_filter: String,
    pub tones_lib_expanded_id: Option<String>,
    pub tones_lib_editing_id: Option<String>,
    pub tones_lib_edit_name: TextEdit,
    pub tones_lib_edit_tags: TextEdit,
    pub tones_t3k_selected_models: HashSet<String>,
    pub jam_riff_tag_filter: String,
    pub jam_riff_edit_id: Option<String>,
    pub jam_riff_edit_categories: TextEdit,
    pub jam_riff_edit_favorite: bool,
    pub jam_riff_edit_used: bool,
    pub jam_riff_edit_song: TextEdit,
    pub jam_riff_edit_preset_id: String,
    pub jam_riff_export_rate: i32,
    pub jam_riff_repeat: bool,
    pub setlist_effects_edit_mode: bool,
    pub setlist_dragging_pad: Option<usize>,
    pub dragging_preset_id: Option<String>,
    pub tuner_ref_editing: bool,
    pub tuner_ref_edit: TextEdit,
    pub metronome_bpm_editing: bool,
    pub metronome_bpm_edit: TextEdit,
    pub riff_library_path_edit: TextEdit,
    pub settings_col_search: TextEdit,
    pub last_seen_preset_saved_seq: u64,
    pub ts_auth_checked_sid: String,
    pub dynamic_widths: std::collections::HashMap<String, f32>,
    pub knob_edit_dummy: TextEdit,
    pub gate_learn_preset_id: String,
    pub last_spectrum_watch_key: String,
    pub multi_rig_save_name: TextEdit,
    pub blend_new_param_key: String,
    pub layout_designer_undo: Vec<Vec<(String, f32, f32, String)>>,
    pub layout_designer_redo: Vec<Vec<(String, f32, f32, String)>>,
    pub layout_designer_snap_grid: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresetFilter {
    All,
    Favorites,
    Factory,
    User,
}

impl AppState {
    pub fn new() -> Self {
        let asset_root = resolve_ui_asset_root();
        let profile = std::env::var("SOUNDSHED_RUNE_PROFILE").ok();
        let bridge = match EngineBridge::load(profile.as_deref(), &asset_root) {
            Ok(b) => Some(EngineTransport::Standalone(b)),
            Err(e) => {
                eprintln!("[nano-rune] bridge unavailable ({e}); running with built-in demo state");
                None
            }
        };
        Self::from_transport(asset_root, bridge, true)
    }

    /// Creates `AppState` hosted inside JUCE (`RuneUiEditor`) where audio stays 100% in JUCE.
    pub fn new_embedded(asset_root: PathBuf, link: EmbeddedHostLink) -> Self {
        Self::from_transport(asset_root, Some(EngineTransport::Embedded(link)), false)
    }

    fn from_transport(asset_root: PathBuf, bridge: Option<EngineTransport>, pump_sync: bool) -> Self {
        let has_bridge = bridge.is_some();
        let mut proto = ProtocolClient::new(bridge);
        let mut client = ClientState::default();

        if has_bridge {
            proto.start();
            if pump_sync {
                // Pump briefly so initial state (presets, catalog, active preset) arrives before frame 1
                // (crucial for deterministic headless `--snap` rendering!).
                let start = Instant::now();
                while start.elapsed() < std::time::Duration::from_millis(1200) {
                    proto.drain(&mut client);
                    if client.have_state && client.active_preset.is_some() && !client.catalog.is_empty() {
                        std::thread::sleep(std::time::Duration::from_millis(40));
                        proto.drain(&mut client);
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
            } else {
                proto.drain(&mut client);
            }
        }

        if pump_sync && client.active_preset.is_none() {
            seed_fallback_state(&mut client);
        }

        // Apply CLI/env theme override if set (handy for headless theme verification)
        if let Ok(theme_env) = std::env::var("SOUNDSHED_RUNE_THEME") {
            if !theme_env.is_empty() {
                client.theme = theme_env;
            }
        }
        if let Ok(density_env) = std::env::var("SOUNDSHED_RUNE_DENSITY") {
            client.density = match density_env.as_str() {
                "full" => DensityMode::Full,
                "compact" => DensityMode::Compact,
                _ => DensityMode::Auto,
            };
        }

        // Pick a rich initial selected node (prefer amp or first effect node)
        let selected_node_id = pick_initial_node(&client);
        if has_bridge && !selected_node_id.is_empty() {
            proto.request_effect_response_in(&client, &selected_node_id);
        }

        let assets = Assets::new(asset_root, Arc::new(|| {}));

        Self {
            client,
            proto,
            assets,
            page: Page::Chain,
            viewport: [1280.0, 820.0],
            selected_node_id,
            effect_tab_advanced: false,
            controls_collapsed: false,
            chain_collapsed: false,
            chain_wrap: true,
            chain_icons_mode: false,
            chain_area_height: 220.0,
            preset_chooser_open: false,
            preset_chooser_tab: 0,
            preset_chooser_folder: String::new(),
            preset_search: TextEdit::new(""),
            preset_filter: PresetFilter::All,
            preset_new_folder_name: TextEdit::new(""),
            new_preset_menu_open: false,
            preset_extra_menu_open: false,
            save_preset_modal_open: false,
            save_preset_as_mode: false,
            save_preset_name: TextEdit::new(""),
            save_preset_category: TextEdit::new(""),
            save_preset_desc: TextEdit::new(""),
            save_preset_tags: TextEdit::new(""),
            save_preset_selected_tags: HashSet::new(),
            save_preset_folder_id: String::new(),
            save_preset_folder_open: false,
            save_preset_tab: 0,
            save_preset_designed_peak: None,
            pending_preset_action: None,
            after_save_action: None,
            editing_knob: None,
            layout_picker_open: false,
            layout_picker_scope: "effectType".to_string(),
            layout_picker_keyword: TextEdit::new(""),
            confirm_delete_preset_id: None,
            confirm_delete_scene_id: None,
            preset_details_id: None,
            theme_flyout_open: false,
            controls_sheet_open: false,
            options_sheet_open: false,
            global_eq_open: false,
            input_levelling_flyout_open: false,
            input_levelling_tab: 0,
            input_levelling_modal_open: false,
            input_levelling_name: TextEdit::new(""),
            input_mode_flyout_open: false,
            gate_settings_flyout_open: false,
            output_status_flyout_open: false,
            bpm_popover_open: false,
            demo_clip_menu_open: false,
            tuner_modal_open: false,
            metronome_modal_open: false,
            midi_modal_open: false,
            midi_modal_tab: 0,
            looper_strip_open: false,
            looper_layers_open: false,
            looper_projects_open: false,
            looper_options_open: false,
            looper_title_edit: TextEdit::new("Untitled Loop"),
            effect_presets_menu_open: false,
            effect_preset_save_name: TextEdit::new(""),
            effect_dsp_drawer_open: false,
            effect_rename_node_id: None,
            effect_rename_edit: TextEdit::new(""),
            scene_rename_id: None,
            scene_rename_edit: TextEdit::new(""),
            ir_slot_drawer_open: false,
            effect_picker: None,
            picker_category: "all".to_string(),
            picker_search: TextEdit::new(""),
            resource_picker: None,
            resource_search: TextEdit::new(""),
            context_menu: None,
            enum_menu: None,
            midi_learn_menu: None,
            chain_mixer_view: false,
            tones_tab: 1, // Default to Your Presets (always populated locally)
            tones_community_section: 0,
            tones_community_search: TextEdit::new(""),
            tones_community_list_view: false,
            tones_local_folder: String::new(),
            tones_local_search: TextEdit::new(""),
            tones_local_filter: PresetFilter::All,
            tones_local_sort_rating: false,
            tones_local_setlist_open: true,
            tones_t3k_mode: 0,
            tones_t3k_search: TextEdit::new(""),
            tones_t3k_category: "all".to_string(),
            tones_t3k_sort: "popular".to_string(),
            tones_lib_source: "all".to_string(),
            tones_lib_kind: "all".to_string(),
            tones_lib_search: TextEdit::new(""),
            tones_lib_arch: "any".to_string(),
            tones_lib_sort: "name".to_string(),
            tones_lib_page: 0,
            tones_lib_selected: std::collections::HashSet::new(),
            tones_presets_page: 0,
            preset_chooser_page: 0,
            resource_picker_tab: 0,
            resource_picker_index_sig: String::new(),
            jam_section: 2, // Default to Scale Guide (interactive fretboard ready immediately)
            jam_backing_search: TextEdit::new(""),
            jam_practice_tab: 0,
            jam_practice_link_title: TextEdit::new(""),
            jam_practice_link_url: TextEdit::new(""),
            jam_riff_search: TextEdit::new(""),
            jam_riff_filter: 0,
            jam_riff_capture_open: false,
            jam_riff_save_title: TextEdit::new("New Riff"),
            setlist_editing_bank: false,
            setlist_bank_name_edit: TextEdit::new(""),
            settings_tab: 0,
            settings_perf_subtab: 0,
            settings_ui_subtab: 0,
            settings_col_subtab: 0,
            page_before_settings: Page::Chain,
            dragging_node_id: None,
            drag_hover_target: None,
            scene_drag_hover: None,
            eq_plot_width: 0.0,
            global_eq_plot_width: 0.0,
            eq_drag_state: None,
            last_telemetry_paint: Instant::now(),
            last_input_mode_rect: None,
            last_response_node_id: String::new(),
            last_response_sig: String::new(),
            last_ir_align_sig: String::new(),
            lease_last_renew: Instant::now(),
            gate_learn_applied_sig: String::new(),
            eq_drag_start: None,
            spatial_drag_start: None,
            enum_picker_search: TextEdit::new(""),
            enum_picker_group: String::new(),
            youtube_api_key_edit: TextEdit::new(""),
            hosted_plugin_search: TextEdit::new(""),
            hosted_plugin_favs_only: false,
            update_modal_open: false,
            ts_auth_modal_open: false,
            ts_auth_email: TextEdit::new(""),
            ts_auth_code: TextEdit::new(""),
            ts_publish_modal_open: false,
            ts_publish_title: TextEdit::new(""),
            ts_publish_desc: TextEdit::new(""),
            ts_publish_tags: TextEdit::new(""),
            practice_eq_modal_open: false,
            practice_loop_name: TextEdit::new("Verse 1"),
            riff_save_tags: TextEdit::new(""),
            riff_save_notes: TextEdit::new(""),
            blend_editor_open: false,
            blend_editor_draft: crate::model_ext::BlendDefinition::default(),
            blend_editor_name: TextEdit::new("My NAM Blend"),
            blend_editor_search: TextEdit::new(""),
            composite_editor_open: false,
            composite_editor_id: String::new(),
            composite_editor_name: TextEdit::new("My Composite Effect"),
            composite_editor_category: "channel".to_string(),
            composite_editor_desc: TextEdit::new(""),
            composite_editor_params: Vec::new(),
            composite_editor_resources: Vec::new(),
            layout_designer_open: false,
            layout_designer_effect_type: String::new(),
            layout_designer_blend_id: String::new(),
            layout_designer_id: String::new(),
            layout_designer_name: TextEdit::new("Custom Layout"),
            layout_designer_w: 560.0,
            layout_designer_h: 320.0,
            layout_designer_bg_hex: TextEdit::new("#181B22"),
            layout_designer_bg_image_id: String::new(),
            layout_designer_use_default: false,
            layout_designer_controls: Vec::new(),
            layout_designer_selected_idx: None,
            wasm_designer_open: false,
            wasm_designer_node_id: String::new(),
            wasm_designer_name: TextEdit::new("Custom WASM Effect"),
            wasm_designer_category: "utility".to_string(),
            wasm_designer_desc: TextEdit::new(""),
            midi_add_target_open: false,
            midi_add_target_scope: "global".to_string(),
            midi_add_target_search: TextEdit::new(""),
            setlist_assign_pad: 0,
            resource_picker_for_cab_match: false,
            confirm_modal: None,
            command_palette_open: false,
            command_palette_query: TextEdit::new(""),
            audio_dropdown_open: None,
            looper_layer_rename_id: None,
            looper_layer_rename_edit: TextEdit::new(""),
            tones_local_tag_filter: String::new(),
            tones_local_new_folder: TextEdit::new(""),
            tones_local_renaming_folder: None,
            tones_local_rename_edit: TextEdit::new(""),
            tones_lib_tag_filter: String::new(),
            tones_lib_expanded_id: None,
            tones_lib_editing_id: None,
            tones_lib_edit_name: TextEdit::new(""),
            tones_lib_edit_tags: TextEdit::new(""),
            tones_t3k_selected_models: HashSet::new(),
            jam_riff_tag_filter: String::new(),
            jam_riff_edit_id: None,
            jam_riff_edit_categories: TextEdit::new(""),
            jam_riff_edit_favorite: false,
            jam_riff_edit_used: false,
            jam_riff_edit_song: TextEdit::new(""),
            jam_riff_edit_preset_id: String::new(),
            jam_riff_export_rate: 0,
            jam_riff_repeat: true,
            setlist_effects_edit_mode: false,
            setlist_dragging_pad: None,
            dragging_preset_id: None,
            tuner_ref_editing: false,
            tuner_ref_edit: TextEdit::new("440.0"),
            metronome_bpm_editing: false,
            metronome_bpm_edit: TextEdit::new("120.0"),
            riff_library_path_edit: TextEdit::new(""),
            settings_col_search: TextEdit::new(""),
            last_seen_preset_saved_seq: 0,
            ts_auth_checked_sid: String::new(),
            dynamic_widths: std::collections::HashMap::new(),
            knob_edit_dummy: TextEdit::new(""),
            gate_learn_preset_id: String::new(),
            last_spectrum_watch_key: String::new(),
            multi_rig_save_name: TextEdit::new("Multi-Rig Mix"),
            blend_new_param_key: "drive".to_string(),
            layout_designer_undo: Vec::new(),
            layout_designer_redo: Vec::new(),
            layout_designer_snap_grid: true,
        }
    }

    pub fn theme(&self) -> Theme {
        Theme::by_name(&self.client.theme)
    }

    /// Web UI's compact breakpoint rule (`compactMode.ts` / `WideFrame.cpp`):
    /// compact at or below 980 wide or 620 high unless overridden by `density`.
    pub fn is_wide(&self) -> bool {
        match self.client.density {
            DensityMode::Full => true,
            DensityMode::Compact => false,
            DensityMode::Auto => self.viewport[0] > 980.0 && self.viewport[1] > 620.0,
        }
    }

    /// Compact split view: shows chain over effect editor simultaneously when height >= 520.
    pub fn is_split(&self) -> bool {
        self.is_wide() || self.viewport[1] >= 520.0
    }

    pub fn has_active_text_input(&self) -> bool {
        self.editing_knob.is_some()
            || self.effect_rename_node_id.is_some()
            || self.scene_rename_id.is_some()
            || self.save_preset_modal_open
            || self.preset_chooser_open
            || self.effect_picker.is_some()
            || self.resource_picker.is_some()
            || self.enum_menu.is_some()
            || self.command_palette_open
            || self.ts_auth_modal_open
            || self.ts_publish_modal_open
            || self.jam_riff_capture_open
            || self.blend_editor_open
            || self.composite_editor_open
            || self.layout_designer_open
            || self.wasm_designer_open
            || self.input_levelling_modal_open
            || self.setlist_editing_bank
            || self.looper_layer_rename_id.is_some()
            || self.tones_local_renaming_folder.is_some()
            || self.tones_lib_editing_id.is_some()
            || self.tuner_ref_editing
            || self.metronome_bpm_editing
            || self.midi_add_target_open
    }

    pub fn ask_confirm(&mut self, title: impl Into<String>, message: impl Into<String>, confirm_label: impl Into<String>, action: ConfirmAction) {
        self.confirm_modal = Some(ConfirmModalState {
            title: title.into(),
            message: message.into(),
            confirm_label: confirm_label.into(),
            action,
        });
    }

    pub fn execute_confirm_action(&mut self, action: ConfirmAction) {
        match action {
            ConfirmAction::DeletePreset(id) => {
                self.proto.delete_preset(&id);
                if self.preset_details_id.as_deref() == Some(id.as_str()) {
                    self.preset_details_id = None;
                }
            }
            ConfirmAction::DeleteScene(id) => {
                self.proto.remove_scene(&id);
            }
            ConfirmAction::DeleteRiff(id) => {
                self.proto.delete_riff(&id);
            }
            ConfirmAction::DeleteFolder(id) => {
                self.proto.delete_preset_folder(&id);
                if self.tones_local_folder == id {
                    self.tones_local_folder.clear();
                }
            }
            ConfirmAction::DeleteLibraryResource(rtype, id) => {
                self.proto.delete_library_resource(&rtype, &id);
                self.tones_lib_selected.remove(&id);
            }
            ConfirmAction::DeleteSetlistBank(id) => {
                self.proto.delete_setlist(&id);
            }
            ConfirmAction::ClearSetlistPad(sl_id, slot_idx) => {
                self.proto.set_setlist_slot(&sl_id, slot_idx, "");
            }
            ConfirmAction::ClearLooper => {
                self.proto.looper_cmd("clear");
            }
            ConfirmAction::LoadLooperProject(id) => {
                self.proto.load_looper_project(&id);
                self.looper_projects_open = false;
            }
            ConfirmAction::DeleteLooperProject(id) => {
                self.proto.delete_looper_project(&id);
            }
            ConfirmAction::DeleteCommunityItem(id) => {
                self.proto.ts_delete_item(&self.client, &id);
            }
            ConfirmAction::DeleteBlend(id) => {
                self.proto.send("deleteBlendDefinition", serde_json::json!({ "id": id }));
                self.client.ext.blends.retain(|b| b.id != id);
            }
        }
    }

    pub fn close_all_popovers(&mut self) {
        let was_midi = self.midi_modal_open;
        let was_tuner = self.tuner_modal_open;
        let was_out_status = self.output_status_flyout_open;
        let was_riff_modal = self.jam_riff_capture_open;
        self.preset_chooser_open = false;
        self.new_preset_menu_open = false;
        self.preset_extra_menu_open = false;
        self.save_preset_modal_open = false;
        self.save_preset_folder_open = false;
        self.layout_picker_open = false;
        self.editing_knob = None;
        self.confirm_delete_preset_id = None;
        self.confirm_delete_scene_id = None;
        self.confirm_modal = None;
        self.command_palette_open = false;
        self.audio_dropdown_open = None;
        self.tuner_ref_editing = false;
        self.metronome_bpm_editing = false;
        self.preset_details_id = None;
        self.theme_flyout_open = false;
        self.controls_sheet_open = false;
        self.options_sheet_open = false;
        self.global_eq_open = false;
        self.input_levelling_flyout_open = false;
        self.input_levelling_modal_open = false;
        self.input_mode_flyout_open = false;
        self.gate_settings_flyout_open = false;
        self.output_status_flyout_open = false;
        if was_out_status {
            self.proto.stop_loudness_watch(1);
        }
        self.bpm_popover_open = false;
        self.demo_clip_menu_open = false;
        self.tuner_modal_open = false;
        self.metronome_modal_open = false;
        self.midi_modal_open = false;
        if was_midi {
            self.proto.send("setMidiLogEnabled", serde_json::json!({ "enabled": false }));
            self.proto.send("cancelMidiLearn", serde_json::json!({}));
            self.proto.send("armKeyLearn", serde_json::json!({ "slotId": "" }));
            self.client.ext.automation.midi_learn_slot_id.clear();
            self.client.ext.automation.key_learn_slot_id.clear();
        }
        if was_tuner {
            self.client.ext.tuner.intonation.reset_readings();
            self.client.ext.tuner_cent_history.clear();
            self.proto.tuner_action("stop", serde_json::json!({}));
        }
        self.jam_riff_capture_open = false;
        if was_riff_modal {
            if self.client.ext.riffs.capture.active || self.client.ext.riffs.capture.armed {
                self.proto.stop_riff_capture();
            }
            if !self.client.ext.riffs.playing_take_id.is_empty() || self.client.demo_playing {
                self.proto.send("stopDemoAudio", serde_json::json!({}));
                self.client.ext.riffs.playing_take_id.clear();
            }
            self.jam_riff_edit_id = None;
        }
        self.effect_presets_menu_open = false;
        self.effect_picker = None;
        self.resource_picker = None;
        self.resource_picker_for_cab_match = false;
        self.context_menu = None;
        self.enum_menu = None;
        self.midi_learn_menu = None;
        self.update_modal_open = false;
        self.ts_auth_modal_open = false;
        self.ts_publish_modal_open = false;
        self.practice_eq_modal_open = false;
        self.blend_editor_open = false;
        self.composite_editor_open = false;
        self.layout_designer_open = false;
        self.wasm_designer_open = false;
        self.midi_add_target_open = false;
        self.client.ext.community_pack_detail = None;
        self.client.ext.community_item_detail = None;
    }

    pub fn open_preset_details(&mut self, preset_id: &str) {
        self.preset_details_id = Some(preset_id.to_string());
        if self.client.active_preset.as_ref().is_some_and(|p| p.id == preset_id) {
            self.client.ext.inspected_preset = self.client.active_preset.clone();
        } else {
            self.client.ext.inspected_preset = None;
            self.proto.get_preset_by_id(preset_id);
        }
    }

    pub fn select_node(&mut self, node_id: String) {
        self.selected_node_id = node_id.clone();
        self.effect_tab_advanced = false;
        self.effect_presets_menu_open = false;
        self.enum_menu = None;
        self.context_menu = None;
        if !self.is_split() {
            self.page = Page::Effect;
        }
        self.request_response_if_needed();
    }

    pub fn ensure_valid_selection(&mut self) {
        let valid = self
            .client
            .active_preset
            .as_ref()
            .is_some_and(|p| {
                self.selected_node_id == INPUT_NODE_ID
                    || self.selected_node_id == OUTPUT_NODE_ID
                    || p.graph.find_node(&self.selected_node_id).is_some()
            });
        if !valid {
            self.selected_node_id = pick_initial_node(&self.client);
            self.effect_tab_advanced = false;
        }
    }

    pub fn request_response_if_needed(&mut self) {
        if self.selected_node_id.is_empty()
            || self.selected_node_id == INPUT_NODE_ID
            || self.selected_node_id == OUTPUT_NODE_ID
        {
            return;
        }
        let sig = self
            .client
            .active_preset
            .as_ref()
            .and_then(|p| p.graph.find_node(&self.selected_node_id))
            .map(|n| {
                let mut s = format!("{}|{}|", n.id, n.node_type);
                for (k, v) in &n.params {
                    s.push_str(&format!("{k}={v:.3};"));
                }
                if let Some(r) = n.resource_at(0) {
                    s.push_str(&r.resource_id);
                    s.push('|');
                    s.push_str(&r.file_path);
                }
                s.push('|');
                if let Some(r1) = n.resource_at(1) {
                    s.push_str(&r1.resource_id);
                    s.push('|');
                    s.push_str(&r1.file_path);
                }
                s
            })
            .unwrap_or_default();
        if sig != self.last_response_sig || self.selected_node_id != self.last_response_node_id {
            self.last_response_node_id = self.selected_node_id.clone();
            self.last_response_sig = sig;
            if let Some(node) = self
                .client
                .active_preset
                .as_ref()
                .and_then(|p| p.graph.find_node(&self.selected_node_id))
            {
                self.proto.request_effect_response_for(node);
                if Self::node_needs_spectrum(&node.node_type) {
                    self.proto.watch_spectrum("preset", &node.id);
                    self.last_spectrum_watch_key = format!("preset::{}", node.id);
                } else if !self.last_spectrum_watch_key.is_empty() && !self.global_eq_open {
                    self.proto.stop_spectrum_watch();
                    self.last_spectrum_watch_key.clear();
                }
                if node.node_type.eq_ignore_ascii_case(GUID_IR_CAB) {
                    let ir_a = node.resource_at(0);
                    let ir_b = node.resource_at(1);
                    let a_id = ir_a.map(|r| r.resource_id.as_str()).unwrap_or("");
                    let b_id = ir_b.map(|r| r.resource_id.as_str()).unwrap_or("");
                    if !a_id.is_empty() || !b_id.is_empty() {
                        let ia_sig = format!("{a_id}|{b_id}");
                        if ia_sig != self.last_ir_align_sig {
                            self.last_ir_align_sig = ia_sig;
                            self.proto.analyze_ir_alignment(ir_a, ir_b);
                        }
                        let off = node.param("slotBOffset", 0.0);
                        self.proto.request_ir_alignment_response(ir_a, ir_b, off, serde_json::json!(node.params));
                    }
                }
            }
        }
    }

    pub fn node_needs_spectrum(node_type: &str) -> bool {
        node_type.eq_ignore_ascii_case(GUID_PARAMETRIC_EQ)
            || node_type.eq_ignore_ascii_case(GUID_GRAPHIC_EQ)
            || node_type.eq_ignore_ascii_case(GUID_IR_CAB)
            || node_type.eq_ignore_ascii_case(GUID_SIMPLE_CAB)
            || node_type.eq_ignore_ascii_case(crate::model_ext::GUID_PICKUP_MATCH)
            || node_type.eq_ignore_ascii_case(crate::model_ext::GUID_MULTIBAND_COMP)
            || node_type.eq_ignore_ascii_case(crate::model_ext::GUID_MULTIBAND_DIST)
    }

    pub fn is_heavy_modal_open(&self) -> bool {
        self.preset_chooser_open
            || self.save_preset_modal_open
            || self.preset_details_id.is_some()
            || self.effect_picker.is_some()
            || self.resource_picker.is_some()
            || self.theme_flyout_open
            || self.midi_modal_open
            || self.metronome_modal_open
            || self.layout_picker_open
            || self.pending_preset_action.is_some()
            || self.update_modal_open
            || self.ts_auth_modal_open
            || self.ts_publish_modal_open
            || self.blend_editor_open
            || self.composite_editor_open
            || self.layout_designer_open
            || self.wasm_designer_open
            || self.practice_eq_modal_open
            || self.client.ext.community_pack_detail.is_some()
            || self.client.ext.community_item_detail.is_some()
            || self.confirm_modal.is_some()
            || self.command_palette_open
    }

    pub fn dismiss_other_input_hint(&mut self) {
        let h = &mut self.client.ext.other_input_hint;
        if let Some(sugg) = h.suggested_mode.take() {
            if !h.source_mode.is_empty() {
                h.dismissed_pair = Some(format!("{}->{sugg}", h.source_mode));
            }
        }
        h.shown_at = None;
        h.hovered = false;
    }

    pub fn hide_other_input_hint(&mut self) {
        let h = &mut self.client.ext.other_input_hint;
        h.suggested_mode = None;
        h.shown_at = None;
        h.hovered = false;
    }

    /// Gatekeeper for switching away from the active preset: prompts Save / Discard / Cancel
    /// if the current preset has unsaved edits.
    pub fn request_preset_action(&mut self, action: PendingPresetAction) {
        if self.client.active_preset_dirty && self.client.active_preset.is_some() {
            self.pending_preset_action = Some(action);
        } else {
            self.execute_preset_action(action);
        }
    }

    pub fn execute_preset_action(&mut self, action: PendingPresetAction) {
        self.pending_preset_action = None;
        self.client.active_preset_dirty = false;
        match action {
            PendingPresetAction::LoadPreset(id) => {
                self.proto.load_preset(&id);
                self.preset_chooser_open = false;
                self.preset_details_id = None;
            }
            PendingPresetAction::StepPreset(delta) => {
                self.proto.step_preset(&self.client, delta as isize);
            }
            PendingPresetAction::RandomPreset => {
                self.proto.load_random_preset(&self.client);
            }
            PendingPresetAction::NewPreset(cfg) => {
                if cfg.is_empty() {
                    self.proto.new_preset();
                } else {
                    self.proto.new_preset_with(&cfg);
                }
                self.new_preset_menu_open = false;
            }
            PendingPresetAction::TrailNav(pos) => {
                if let Some(id) = self.client.preset_trail.get(pos).cloned() {
                    self.client.preset_trail_pos = pos;
                    self.proto.load_preset(&id);
                }
            }
            PendingPresetAction::LoadComposite(id) => {
                self.proto.send("loadCompositePreset", serde_json::json!({ "id": id }));
                self.preset_chooser_open = false;
            }
            PendingPresetAction::SelectSetlistCursor(idx) => {
                self.proto.set_setlist_cursor(idx);
            }
        }
    }

    pub fn handle_dropped_file(&mut self, path: &str) {
        let lower = path.to_lowercase();
        if lower.ends_with(".soundshed.preset") || lower.ends_with(".presets") || lower.ends_with(".zip") {
            self.proto.send("importPresetArchiveFile", serde_json::json!({ "filePath": path }));
            self.client.set_toast("Importing preset archive...");
        } else if lower.ends_with(".gp") || lower.ends_with(".gp3") || lower.ends_with(".gp4") || lower.ends_with(".gp5") || lower.ends_with(".gpx") || lower.ends_with(".musicxml") {
            self.page = Page::Jam;
            self.jam_section = 4;
            self.jam_practice_tab = 1;
            self.proto.send("requestPracticeToolTab", serde_json::json!({ "path": path }));
            self.client.set_toast("Loading tablature...");
        } else if lower.ends_with(".nam") {
            let target_nid = self.client.active_preset.as_ref().and_then(|p| {
                p.graph
                    .find_node(&self.selected_node_id)
                    .filter(|n| self.client.find_effect_type(&n.node_type).is_some_and(|e| e.resource_type == "nam"))
                    .or_else(|| {
                        p.graph.nodes.iter().find(|n| {
                            self.client.find_effect_type(&n.node_type).is_some_and(|e| e.resource_type == "nam")
                        })
                    })
                    .map(|n| n.id.clone())
            });
            if let Some(nid) = target_nid {
                self.proto.set_node_resource_with_path(&mut self.client, &nid, "nam", "", path, 0);
                self.client.set_toast("Loaded dropped NAM model");
            } else {
                self.proto.save_local_library_resource(path, "nam", "", false);
                self.client.set_toast("Imported NAM model into Library");
            }
        } else if lower.ends_with(".wav") || lower.ends_with(".aif") || lower.ends_with(".aiff") || lower.ends_with(".mp3") || lower.ends_with(".flac") {
            if self.page == Page::Jam && self.jam_section == 4 {
                self.proto.send("loadPracticeToolFile", serde_json::json!({ "path": path }));
                self.client.set_toast("Loading audio into Practice Tool...");
            } else if self.page == Page::Jam && self.jam_section == 3 {
                self.proto.send("importRiffWav", serde_json::json!({ "filePath": path }));
                self.client.set_toast("Importing riff audio...");
            } else if lower.ends_with(".wav") {
                let target_nid = self.client.active_preset.as_ref().and_then(|p| {
                    p.graph
                        .find_node(&self.selected_node_id)
                        .filter(|n| self.client.find_effect_type(&n.node_type).is_some_and(|e| e.resource_type == "ir"))
                        .or_else(|| {
                            p.graph.nodes.iter().find(|n| {
                                self.client.find_effect_type(&n.node_type).is_some_and(|e| e.resource_type == "ir")
                            })
                        })
                        .map(|n| n.id.clone())
                });
                if let Some(nid) = target_nid {
                    self.proto.set_node_resource_with_path(&mut self.client, &nid, "ir", "", path, 0);
                    self.client.set_toast("Loaded dropped IR");
                } else {
                    self.proto.save_local_library_resource(path, "ir", "", false);
                    self.client.set_toast("Imported IR into Library");
                }
            }
        }
    }

    pub fn poll_engine(&mut self) -> bool {
        let drain = self.proto.drain_with_kind(&mut self.client);
        let mut should_repaint = drain.state_changed;

        // Host-requested Settings open (`openSettings`)
        if self.client.pending_open_settings {
            self.client.pending_open_settings = false;
            if self.page != Page::Settings {
                self.page_before_settings = self.page;
                self.page = Page::Settings;
            }
            should_repaint = true;
        }

        // OS file drag-and-drop (`runeFilesDropped`)
        if !self.client.pending_dropped_files.is_empty() {
            let files: Vec<String> = self.client.pending_dropped_files.drain(..).collect();
            for fp in files {
                self.handle_dropped_file(&fp);
            }
            should_repaint = true;
        }

        // Fire queued post-save navigation ONLY after engine confirms `presetSaved`
        if self.client.preset_saved_seq != self.last_seen_preset_saved_seq {
            self.last_seen_preset_saved_seq = self.client.preset_saved_seq;
            if let Some(act) = self.after_save_action.take() {
                self.execute_preset_action(act);
                should_repaint = true;
            }
        }

        // Validate persisted Tone Sharing session on startup / session change
        let sid = self.client.ext.setting_str("toneSharing.sessionId", "");
        if !sid.is_empty() && sid != self.ts_auth_checked_sid && self.client.ext.community_user.is_none() {
            self.ts_auth_checked_sid = sid;
            self.proto.ts_auth_me(&mut self.client);
        }

        // Auto-dismiss notification toast after 4 seconds
        if self.client.toast.is_some() {
            if let Some(ts) = self.client.toast_at {
                if ts.elapsed() >= std::time::Duration::from_millis(4000) {
                    self.client.toast = None;
                    self.client.toast_at = None;
                    should_repaint = true;
                }
            }
        }

        // Expire stale spectrum curves after 1 second of silence/bypass
        if !self.client.spectrum_bins.is_empty() {
            if let Some(ts) = self.client.spectrum_updated_at {
                if ts.elapsed() >= std::time::Duration::from_millis(1000) {
                    self.client.spectrum_bins.clear();
                    self.client.output_spectrum_bins.clear();
                    self.client.spectrum_updated_at = None;
                    should_repaint = true;
                }
            }
        }

        // Stop Scale Guide live pitch listener when user navigates away from Scale Guide
        if self.client.ext.scale_guide.listen_enabled && !(self.page == Page::Jam && self.jam_section == 2) {
            self.client.ext.scale_guide.listen_enabled = false;
            if !self.tuner_modal_open {
                self.proto.tuner_action("stop", serde_json::json!({}));
            }
        }

        // Auto-dismiss detected other-input signal hint after 8 seconds (unless hovered)
        if self.client.ext.other_input_hint.suggested_mode.is_some()
            && !self.client.ext.other_input_hint.hovered
        {
            if let Some(shown_at) = self.client.ext.other_input_hint.shown_at {
                if shown_at.elapsed() >= std::time::Duration::from_millis(8000) {
                    self.hide_other_input_hint();
                    should_repaint = true;
                }
            }
        }

        // Throttle high-frequency telemetry-only repaints (~24 Hz) and skip them behind heavy modals
        if drain.telemetry_changed && !should_repaint {
            let needs_live_telem = self.tuner_modal_open
                || self.global_eq_open
                || self.input_levelling_flyout_open
                || self.input_levelling_modal_open
                || self.gate_settings_flyout_open
                || self.output_status_flyout_open
                || self.looper_strip_open
                || !self.is_heavy_modal_open();
            if needs_live_telem {
                let min_interval = if self.tuner_modal_open {
                    std::time::Duration::from_millis(24)
                } else {
                    std::time::Duration::from_millis(42)
                };
                if self.last_telemetry_paint.elapsed() >= min_interval {
                    self.last_telemetry_paint = Instant::now();
                    should_repaint = true;
                }
            }
        } else if should_repaint {
            self.last_telemetry_paint = Instant::now();
        }

        // Trigger local index queries when Tones -> Library or Resource Picker (Index tab) filters change
        self.sync_local_index_query_if_needed();

        if drain.state_changed || drain.telemetry_changed {
            self.ensure_valid_selection();
            self.request_response_if_needed();
            // Auto-apply Gate Learn threshold when engine reports "done" (guarded against preset switch)
            let gl = &self.client.ext.gate_learn;
            if gl.state == "done" {
                let sig = format!("{}:{}:{:.2}:{}", gl.scope, gl.node_id, gl.threshold_db, gl.bands_threshold_db.len());
                let same_preset = self.gate_learn_preset_id.is_empty()
                    || self.gate_learn_preset_id == self.client.active_preset_id;
                if sig != self.gate_learn_applied_sig && same_preset {
                    self.gate_learn_applied_sig = sig;
                    if gl.scope == "global" || gl.node_id == "global_gate" {
                        self.client.global_chain.gate_threshold_db = gl.threshold_db;
                        self.proto.set_global_chain_param("gate.threshold", serde_json::json!(gl.threshold_db));
                    } else if !gl.node_id.is_empty() {
                        let nid = gl.node_id.clone();
                        let bands = gl.bands_threshold_db.clone();
                        let thr = gl.threshold_db;
                        if !bands.is_empty() {
                            for (i, bt) in bands.iter().enumerate() {
                                self.proto.set_node_param(&mut self.client, &nid, &format!("threshold{}", i + 1), *bt);
                            }
                        } else {
                            self.proto.set_node_param(&mut self.client, &nid, "threshold", thr);
                        }
                    }
                }
            } else if gl.state == "listening" {
                self.gate_learn_applied_sig.clear();
                self.gate_learn_preset_id = self.client.active_preset_id.clone();
            }
        }
        // Renew 5-second engine leases every 2 seconds while relevant panels are visible
        if self.lease_last_renew.elapsed() >= std::time::Duration::from_millis(2000) {
            self.lease_last_renew = Instant::now();
            if self.global_eq_open {
                self.proto.watch_spectrum("post", "global_eq");
                self.last_spectrum_watch_key = "post::global_eq".to_string();
            } else if matches!(self.page, Page::Chain | Page::Effect)
                && !self.selected_node_id.is_empty()
                && !self.is_heavy_modal_open()
                && self
                    .client
                    .active_preset
                    .as_ref()
                    .and_then(|p| p.graph.find_node(&self.selected_node_id))
                    .is_some_and(|n| Self::node_needs_spectrum(&n.node_type))
            {
                self.proto.watch_spectrum("preset", &self.selected_node_id);
                self.last_spectrum_watch_key = format!("preset::{}", self.selected_node_id);
            } else if !self.last_spectrum_watch_key.is_empty() {
                self.proto.stop_spectrum_watch();
                self.last_spectrum_watch_key.clear();
            }
            if self.effect_dsp_drawer_open && !self.selected_node_id.is_empty() {
                self.proto.watch_loudness("preset", &self.selected_node_id);
            }
            if self.output_status_flyout_open {
                self.proto.watch_loudness("output", "");
            }
            if self.page == Page::Settings && self.settings_tab == 1 && self.client.ext.environment.audio_device_settings {
                self.proto.audio_device_action("watchLevels", serde_json::json!({ "enabled": true }));
            }
        }
        should_repaint
    }

    pub fn sync_local_index_query_if_needed(&mut self) {
        // 1. Tones -> Library tab
        if self.page == Page::Tones && self.tones_tab == 3 {
            let needs_index = self.tones_lib_source == "all"
                || self.tones_lib_source == "all_folders"
                || self.tones_lib_source.starts_with("folder:");
            if needs_index {
                let (scope, folder_path, library_filter) = if let Some(fp) = self.tones_lib_source.strip_prefix("folder:") {
                    ("subfolders", fp, "")
                } else if self.tones_lib_source == "all_folders" {
                    ("all", "", "")
                } else {
                    ("all", "", "notIn")
                };
                let sig = format!(
                    "tlib|{}|{}|{}|{}|{}|{}",
                    scope,
                    folder_path,
                    library_filter,
                    self.tones_lib_kind,
                    self.tones_lib_sort,
                    self.tones_lib_search.text.trim()
                );
                if sig != self.client.ext.local_index.last_query_sig {
                    self.client.ext.local_index.last_query_sig = sig;
                    self.tones_lib_page = 0;
                    self.proto.query_local_index(
                        &mut self.client,
                        scope,
                        folder_path,
                        self.tones_lib_search.text.trim(),
                        &self.tones_lib_kind,
                        library_filter,
                        false,
                        &self.tones_lib_sort,
                        0,
                        200,
                    );
                }
            }
        }

        // 2. Resource Picker modal (All Folders / Index tab)
        if let Some(rp) = &self.resource_picker {
            if self.resource_picker_tab == 1 {
                let sig = format!("rp|{}|{}", rp.resource_type, self.resource_search.text.trim());
                if sig != self.resource_picker_index_sig {
                    self.resource_picker_index_sig = sig;
                    self.client.ext.local_index.last_query_sig.clear();
                    self.proto.query_local_index(
                        &mut self.client,
                        "all",
                        "",
                        self.resource_search.text.trim(),
                        &rp.resource_type,
                        "",
                        false,
                        "name",
                        0,
                        200,
                    );
                }
            }
        }
    }

    pub fn undo_chain(&mut self) {
        if let Some(prev) = self.client.chain_history.undo_stack.pop() {
            if let Some(p) = &mut self.client.active_preset {
                let before = p.graph.clone();
                self.client.chain_history.redo_stack.push(before.clone());
                p.graph = prev;
                self.ensure_valid_selection();
                self.proto.sync_graph_diff_or_full(&self.client, &before);
            }
        }
    }

    pub fn redo_chain(&mut self) {
        if let Some(next) = self.client.chain_history.redo_stack.pop() {
            if let Some(p) = &mut self.client.active_preset {
                let before = p.graph.clone();
                self.client.chain_history.undo_stack.push(before.clone());
                p.graph = next;
                self.ensure_valid_selection();
                self.proto.sync_graph_diff_or_full(&self.client, &before);
            }
        }
    }

    pub fn toggle_ab(&mut self) {
        if let Some(p) = &mut self.client.active_preset {
            let before = p.graph.clone();
            if self.client.chain_history.active_slot_b {
                self.client.chain_history.slot_b = Some(before.clone());
                if let Some(a) = self.client.chain_history.slot_a.clone() {
                    p.graph = a;
                }
                self.client.chain_history.active_slot_b = false;
            } else {
                self.client.chain_history.slot_a = Some(before.clone());
                if let Some(b) = self.client.chain_history.slot_b.clone() {
                    p.graph = b;
                } else {
                    self.client.chain_history.slot_b = Some(before.clone());
                }
                self.client.chain_history.active_slot_b = true;
            }
            self.ensure_valid_selection();
            self.proto.sync_graph_diff_or_full(&self.client, &before);
        }
    }

    pub fn copy_a_to_b(&mut self) {
        if let Some(p) = &self.client.active_preset {
            if self.client.chain_history.active_slot_b {
                self.client.chain_history.slot_a = Some(p.graph.clone());
            } else {
                self.client.chain_history.slot_b = Some(p.graph.clone());
            }
        }
    }
}

fn pick_initial_node(client: &ClientState) -> String {
    let Some(p) = &client.active_preset else {
        return String::new();
    };
    // Prefer an amp node so the effect editor opens with rich controls & artwork
    for n in &p.graph.nodes {
        if n.id == INPUT_NODE_ID || n.id == OUTPUT_NODE_ID {
            continue;
        }
        if let Some(info) = client.find_effect_type(&n.node_type) {
            if info.category.eq_ignore_ascii_case("amp") {
                return n.id.clone();
            }
        }
    }
    p.graph
        .nodes
        .iter()
        .find(|n| n.id != INPUT_NODE_ID && n.id != OUTPUT_NODE_ID)
        .map(|n| n.id.clone())
        .unwrap_or_else(|| INPUT_NODE_ID.to_string())
}

/// Fallback rich demo state only used if `soundshed_rune_bridge.dll` is unavailable.
fn seed_fallback_state(client: &mut ClientState) {
    client.have_state = true;
    client.active_preset_id = "demo-black-album".to_string();
    client.active_scene_id = "solo".to_string();
    client.preset_list = vec![
        PresetSummary {
            id: "demo-black-album".to_string(),
            name: "Black Album (Full Rig)".to_string(),
            category: "Metal".to_string(),
            source: "factory".to_string(),
            description: "High-gain scooped thrash tone".to_string(),
            tags: vec!["metal".to_string(), "high-gain".to_string()],
        },
        PresetSummary {
            id: "demo-clean".to_string(),
            name: "Warm Studio Clean".to_string(),
            category: "Clean".to_string(),
            source: "factory".to_string(),
            description: "Sparkling clean with room ambience".to_string(),
            tags: vec!["clean".to_string()],
        },
    ];
    let graph = SignalGraph {
        nodes: vec![
            GraphNode { id: INPUT_NODE_ID.to_string(), node_type: "input".to_string(), enabled: true, ..Default::default() },
            GraphNode {
                id: "gate1".to_string(),
                node_type: "noise-gate".to_string(),
                title: "Noise Gate".to_string(),
                enabled: true,
                params: BTreeMap::from([("threshold".to_string(), -52.0), ("release".to_string(), 65.0)]),
                ..Default::default()
            },
            GraphNode {
                id: "amp1".to_string(),
                node_type: GUID_NAM_AMP.to_string(),
                title: "Metal Guitar (Mix Ready)".to_string(),
                enabled: true,
                params: BTreeMap::from([
                    ("input".to_string(), 7.68),
                    ("output".to_string(), -2.16),
                    ("bass".to_string(), -3.70),
                    ("mid".to_string(), -1.80),
                    ("treble".to_string(), 0.0),
                    ("presence".to_string(), -2.50),
                ]),
                ..Default::default()
            },
            GraphNode {
                id: "eq1".to_string(),
                node_type: GUID_PARAMETRIC_EQ.to_string(),
                title: "Parametric EQ".to_string(),
                enabled: true,
                params: BTreeMap::from([
                    ("lowFreq".to_string(), 110.0),
                    ("lowGain".to_string(), 2.4),
                    ("lowMidFreq".to_string(), 420.0),
                    ("lowMidGain".to_string(), -3.2),
                    ("highMidFreq".to_string(), 2200.0),
                    ("highMidGain".to_string(), 3.0),
                    ("highFreq".to_string(), 6500.0),
                    ("highGain".to_string(), 1.5),
                ]),
                ..Default::default()
            },
            GraphNode { id: OUTPUT_NODE_ID.to_string(), node_type: "output".to_string(), enabled: true, ..Default::default() },
        ],
        edges: vec![
            GraphEdge { from: INPUT_NODE_ID.to_string(), to: "gate1".to_string(), from_port: 0, to_port: 0 },
            GraphEdge { from: "gate1".to_string(), to: "amp1".to_string(), from_port: 0, to_port: 0 },
            GraphEdge { from: "amp1".to_string(), to: "eq1".to_string(), from_port: 0, to_port: 0 },
            GraphEdge { from: "eq1".to_string(), to: OUTPUT_NODE_ID.to_string(), from_port: 0, to_port: 0 },
        ],
    };
    client.active_preset = Some(Preset {
        id: "demo-black-album".to_string(),
        name: "Black Album (Full Rig)".to_string(),
        category: "Metal".to_string(),
        description: "Demo preset".to_string(),
        tags: Vec::new(),
        designed_peak_input_dbfs: None,
        graph: graph.clone(),
        scenes: vec![
            PresetScene { id: "rhythm".to_string(), title: "Rhythm".to_string(), graph: graph.clone() },
            PresetScene { id: "solo".to_string(), title: "Solo".to_string(), graph },
        ],
        active_scene_id: "solo".to_string(),
    });
    client.catalog = vec![
        EffectTypeInfo {
            effect_type: GUID_NAM_AMP.to_string(),
            name: "Neural Amp (NAM)".to_string(),
            category: "amp".to_string(),
            requires_resource: true,
            resource_type: "nam".to_string(),
            parameters: vec![
                EffectParamInfo { key: "input".into(), name: "Input".into(), unit: "dB".into(), group: "Level".into(), min_value: -24.0, max_value: 24.0, default_value: 0.0, ..Default::default() },
                EffectParamInfo { key: "output".into(), name: "Output".into(), unit: "dB".into(), group: "Level".into(), min_value: -24.0, max_value: 24.0, default_value: 0.0, ..Default::default() },
                EffectParamInfo { key: "bass".into(), name: "Bass".into(), unit: "dB".into(), group: "Tone".into(), min_value: -12.0, max_value: 12.0, default_value: 0.0, ..Default::default() },
                EffectParamInfo { key: "mid".into(), name: "Mid".into(), unit: "dB".into(), group: "Tone".into(), min_value: -12.0, max_value: 12.0, default_value: 0.0, ..Default::default() },
                EffectParamInfo { key: "treble".into(), name: "Treble".into(), unit: "dB".into(), group: "Tone".into(), min_value: -12.0, max_value: 12.0, default_value: 0.0, ..Default::default() },
                EffectParamInfo { key: "presence".into(), name: "Presence".into(), unit: "dB".into(), group: "Tone".into(), min_value: -12.0, max_value: 12.0, default_value: 0.0, ..Default::default() },
            ],
            ..Default::default()
        },
        EffectTypeInfo {
            effect_type: GUID_PARAMETRIC_EQ.to_string(),
            name: "Parametric EQ".to_string(),
            category: "eq".to_string(),
            parameters: vec![
                EffectParamInfo { key: "lowFreq".into(), name: "Low Freq".into(), unit: "Hz".into(), group: "Low".into(), min_value: 20.0, max_value: 500.0, default_value: 100.0, log_taper: true, ..Default::default() },
                EffectParamInfo { key: "lowGain".into(), name: "Low Gain".into(), unit: "dB".into(), group: "Low".into(), min_value: -18.0, max_value: 18.0, default_value: 0.0, ..Default::default() },
                EffectParamInfo { key: "lowMidFreq".into(), name: "Low-Mid Freq".into(), unit: "Hz".into(), group: "Low Mid".into(), min_value: 100.0, max_value: 2000.0, default_value: 400.0, log_taper: true, ..Default::default() },
                EffectParamInfo { key: "lowMidGain".into(), name: "Low-Mid Gain".into(), unit: "dB".into(), group: "Low Mid".into(), min_value: -18.0, max_value: 18.0, default_value: 0.0, ..Default::default() },
                EffectParamInfo { key: "highMidFreq".into(), name: "High-Mid Freq".into(), unit: "Hz".into(), group: "High Mid".into(), min_value: 500.0, max_value: 8000.0, default_value: 2000.0, log_taper: true, ..Default::default() },
                EffectParamInfo { key: "highMidGain".into(), name: "High-Mid Gain".into(), unit: "dB".into(), group: "High Mid".into(), min_value: -18.0, max_value: 18.0, default_value: 0.0, ..Default::default() },
                EffectParamInfo { key: "highFreq".into(), name: "High Freq".into(), unit: "Hz".into(), group: "High".into(), min_value: 1500.0, max_value: 18000.0, default_value: 6000.0, log_taper: true, ..Default::default() },
                EffectParamInfo { key: "highGain".into(), name: "High Gain".into(), unit: "dB".into(), group: "High".into(), min_value: -18.0, max_value: 18.0, default_value: 0.0, ..Default::default() },
            ],
            ..Default::default()
        },
        EffectTypeInfo {
            effect_type: "noise-gate".to_string(),
            name: "Noise Gate".to_string(),
            category: "dynamics".to_string(),
            parameters: vec![
                EffectParamInfo { key: "threshold".into(), name: "Threshold".into(), unit: "dB".into(), group: "Gate".into(), min_value: -90.0, max_value: -10.0, default_value: -60.0, ..Default::default() },
                EffectParamInfo { key: "release".into(), name: "Release".into(), unit: "ms".into(), group: "Gate".into(), min_value: 5.0, max_value: 500.0, default_value: 60.0, ..Default::default() },
            ],
            ..Default::default()
        },
    ];
}

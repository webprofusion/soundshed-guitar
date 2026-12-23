mod confirm_and_filters;
mod fallback;
mod file_drop;
mod init;
mod overlays_and_sync;
mod poll;
mod poll_timers;
mod popovers_and_presets;
#[cfg(test)]
mod tests;
mod types;

use fallback::*;
pub use types::*;

use crate::app_config;
use crate::assets::{Assets, resolve_ui_asset_root};
use crate::bridge::{EmbeddedHostLink, EngineBridge, EngineTransport};
use crate::i18n::{tr, tr_args};
use crate::model::*;
use crate::protocol::ProtocolClient;
use crate::saved_filters::{self, LibraryFilter, SavedFilter};
use crate::text_field::TextEdit;
use crate::theme::Theme;
use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub struct AppState {
    /// On the heap for the reason in `text_field`: it is 13 KB.
    pub client: Box<ClientState>,
    pub proto: ProtocolClient,
    pub assets: Assets,
    /// Meters and signal lights that repaint without a view build.
    pub live_levels: crate::live_levels::LiveLevels,
    /// Which nodes pass signal, lighting the chain's cables; also without a view build.
    pub signal_flow: crate::signal_flow::SignalFlow,
    /// Tuner puck position, smoothed between the engine's ~23 Hz readings without rebuilding the view.
    pub tuner_puck_offset: rune::Live<[f32; 2]>,
    /// Whether `tuner_puck_offset` has snapped to its initial position since the tuner opened.
    pub tuner_puck_snapped: std::cell::Cell<bool>,
    /// Lays out the pages not opened yet while the app is still.
    pub rehearsal: crate::rehearsal::Rehearsal,
    /// When the preset list was opened, while it shows.
    preset_list_opened: Option<Instant>,
    /// Whether the preset list builds rows past the ones in view; see `update_preset_rows_ahead`.
    pub preset_rows_ahead: bool,
    /// The last automation key passed on and when, to tell an OS auto-repeat from a new press.
    pub last_automation_key: Option<(String, std::time::Instant)>,
    /// A Rune text field that takes typing had focus when the app last polled (`Tx::text_focused`).
    pub text_focused: bool,
    /// Set while a knob's wheel or arrow-key nudge runs, so a stepped parameter moves a whole step.
    pub knob_nudge: bool,
    /// The control the mouse wheel last turned, as (key, value shown, value sent, when): wheel
    /// steps that come before the control shows the last one add to it (`ui::widgets::wheel_target`).
    pub wheel_turn: Option<(String, f32, f32, std::time::Instant)>,
    /// What the engine was last asked about Scale Guide listening, as (enabled, chroma).
    pub scale_guide_listen_sent: Option<(bool, bool)>,

    // Navigation & responsive layout state
    pub page: Page,
    pub viewport: [f32; 2],
    pub selected_node_id: String,
    /// Snapshot of node IDs taken right before adding a node from the FX Library;
    /// once the engine replies with the updated graph, the new node is auto-selected.
    pub pending_select_new_node: Option<std::collections::HashSet<String>>,
    pub effect_tab_advanced: bool,
    pub controls_collapsed: bool,
    pub chain_collapsed: bool,
    pub chain_wrap: bool,
    pub chain_icons_mode: bool,
    pub chain_area_height: f32,
    /// Whether the user picked cards or tiles for a compact window, which otherwise picks itself.
    pub chain_size_chosen: bool,
    /// Whether the chain was last drawn as tiles, and its stage's height.
    pub chain_shown: std::cell::Cell<(bool, f32)>,
    /// The window's width less the chain stage's, as last laid out.
    pub chain_stage_inset: f32,

    // Popovers, sheets & modals
    pub preset_chooser_open: bool,
    pub preset_chooser_tab: PresetChooserTab,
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
    pub save_preset_tab: SavePresetTab,
    pub save_preset_designed_peak: Option<f64>,
    pub pending_preset_action: Option<PendingPresetAction>,
    pub after_save_action: Option<PendingPresetAction>,
    pub editing_knob: Option<KnobValueEdit>,
    pub layout_picker_open: bool,
    pub layout_picker_tab: usize, // 0 = Layout, 1 = Rules
    pub layout_picker_selected_id: String,
    pub layout_picker_scope: String, // "effectType"|"preset"|"keyword"
    pub layout_picker_keyword: TextEdit,
    pub preset_details_id: Option<String>,
    pub theme_flyout_open: bool,
    pub controls_sheet_open: bool,
    pub options_sheet_open: bool,
    pub global_eq_open: bool,
    pub input_levelling_flyout_open: bool,
    pub input_levelling_tab: InputLevellingTab,
    pub input_levelling_modal_open: bool,
    pub input_levelling_name: TextEdit,
    pub input_levelling_desc: TextEdit,
    pub pickup_guitar_name: TextEdit,
    pub pickup_custom_open: bool,
    pub preset_details_scene_idx: usize,
    pub community_detail_scene_idx: usize,
    pub multi_rig_save_modal_open: bool,
    pub multi_rig_save_name: TextEdit,
    pub multi_rig_save_desc: TextEdit,
    pub multi_rig_save_tags: TextEdit,
    pub multi_rig_save_selected_tags: HashSet<String>,
    pub midi_edit_slot_id: Option<String>,
    pub midi_edit_label: TextEdit,
    pub midi_edit_address: TextEdit,
    pub input_mode_flyout_open: bool,
    pub gate_settings_flyout_open: bool,
    pub output_status_flyout_open: bool,
    pub bpm_popover_open: bool,
    pub demo_clip_menu_open: bool,
    pub tuner_modal_open: bool,
    pub metronome_modal_open: bool,
    pub midi_modal_open: bool,
    pub midi_modal_tab: MidiModalTab,
    pub looper_strip_open: bool,
    pub looper_layers_open: bool,
    pub looper_projects_open: bool,
    pub looper_options_open: bool,
    pub looper_title_edit: TextEdit,
    pub last_looper_project_sig: String,
    /// What the engine was last told the looper's feature flag is (sync_looper_enabled).
    pub looper_enabled_sent: Option<bool>,
    pub watching_audio_levels: bool,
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
    pub dropdown: Option<DropdownMenu>,
    /// Laid-out `[x, y, w, h]` of popup triggers (dropdowns, the Scale Guide setup), by key.
    pub anchor_rects: std::collections::HashMap<String, [f32; 4]>,
    pub sg_setup_open: bool,
    /// The Community feed was asked for once on opening its tab (the WebView loads it then).
    pub community_autoloaded: bool,
    /// TONE3000 Discover was asked for once on opening its tab.
    pub t3k_autoloaded: bool,
    pub t3k_discover_hero_idx: usize,
    pub t3k_creator_filter: Option<(String, String)>,
    pub t3k_desc_expanded: bool,
    pub t3k_autoselected_tone_id: String,
    pub tones_local_setlist_synced: bool,
    pub pt_last_project_restored: bool,
    pub backing_autoloaded: bool,
    pub backing_player_open: bool,
    pub backing_player_minimized: bool,
    pub backing_player_pos: [f32; 2],
    pub backing_player_viewport: Option<[f32; 4]>,
    pub last_yt_player_sig: String,
    pub practice_tab_sync: Box<PracticeTabSync>,
    pub midi_learn_menu: Option<(String, String, f32, f32)>, // (slot_id, label, x, y)
    pub chain_mixer_view: bool,

    // Tones panel state
    pub tones_tab: TonesTab,
    pub tones_community_section: CommunitySection,
    pub tones_community_search: TextEdit,
    pub tones_community_search_executed: String,
    pub tones_community_search_last_seen: String,
    pub tones_community_search_changed_at: Option<Instant>,
    /// One-shot focus target applied on next layout so inline renames and prompt dialogs
    /// immediately accept typing and Enter without requiring a click first.
    pub pending_focus_key: Option<String>,
    pub tones_community_list_view: bool,
    pub community_packs_offset: usize,
    pub dsp_ceiling_edit: TextEdit,
    pub dsp_cal_edit: TextEdit,
    pub tones_local_folder: String,
    pub tones_local_search: TextEdit,
    pub tones_local_filter: PresetFilter,
    pub tones_local_sort_rating: bool,
    /// The list of places to look in Models & IRs, opened from its toolbar in the compact layout.
    pub tones_lib_places_open: bool,
    pub tones_local_setlist_open: bool,
    pub tones_t3k_mode: T3kMode,
    pub tones_t3k_search: TextEdit,
    pub tones_t3k_category: String,
    pub tones_t3k_sort: String,
    pub tones_lib_source: String, // "all"|"library"|"favorites"|"all_folders"|"folder:<path>"
    pub tones_lib_kind: String,   // "all"|"nam"|"ir"|"cat:<category>"
    pub tones_lib_favorites_only: bool,
    pub tones_lib_source_filter: String, // "any"|"built-in"|"tone3000"|"imported"|"local"
    pub tones_lib_creator_filter: String,
    pub tones_lib_search: TextEdit,
    /// The tag the Models & IRs bulk bar adds to or removes from the selected rows.
    pub tones_lib_bulk_tag: TextEdit,
    pub tones_lib_arch: String, // "any"|"A1"|"A2"
    pub tones_lib_sort: String, // "name"|"modified"|"size"|"creator"|"in_use"
    pub tones_lib_page: usize,
    pub tones_lib_selected: std::collections::HashSet<String>,
    pub tones_presets_page: usize,
    pub preset_chooser_page: usize,
    /// The chooser's multi-select tag chip filters (empty = any tag; AND semantics).
    pub preset_chooser_tags: std::collections::HashSet<String>,
    pub resource_picker_tab: ResourcePickerTab,
    pub resource_picker_index_sig: String,
    pub ir_drawer_search: TextEdit,
    pub rp_source: String, // "all"|"library"|"favorites"|"all_folders"|"folder:<path>"
    pub rp_browse_dir: String,
    pub rp_places_open: bool,
    pub rp_favorites_only: bool,
    pub rp_tag_filter: String,
    pub rp_creator_filter: String,
    pub rp_source_filter: String, // "any"|"built-in"|"tone3000"|"imported"|"local"
    pub rp_status_filter: String, // "all"|"in_use"|"unused"|"not_found"
    pub rp_sort: String,
    pub rp_arch_filter: String,
    pub rp_index_limit: usize,
    pub rp_expanded_id: Option<String>,
    pub rp_pack_open: std::collections::HashMap<String, bool>,
    pub rp_editing_meta_id: Option<String>,
    pub rp_edit_name: TextEdit,
    pub rp_edit_tags: TextEdit,
    pub rp_edit_category: TextEdit,
    pub rp_t3k_mode: RpT3kMode,
    pub rp_t3k_category: String,
    pub rp_t3k_sort: String,
    pub rp_t3k_expanded_tone_id: Option<String>,
    pub rp_t3k_detail_tab: RpT3kDetailTab,
    pub rp_t3k_sig: String,

    // Jam panel state
    pub jam_section: JamSection,
    pub jam_backing_search: TextEdit,
    pub jam_practice_tab: PracticeTab,
    pub pt_mix_open: bool,
    pub jam_practice_link_title: TextEdit,
    pub jam_practice_link_url: TextEdit,
    pub jam_riff_search: TextEdit,
    pub jam_riff_filter: RiffFilter,
    pub jam_riff_capture_open: bool,
    pub jam_riff_save_title: TextEdit,

    // Setlist / Performance Pads state
    /// The bank whose name is being edited: an existing bank's id, or the id Add Bank gave the
    /// bank it created. Its editor shows only on that bank (`setlist_bank_editor_open`).
    pub setlist_editing_bank: Option<String>,
    pub setlist_bank_name_edit: TextEdit,

    // Settings panel state
    pub settings_tab: SettingsTab,
    pub settings_perf_subtab: PerfSubTab,
    pub settings_ui_subtab: UiSubTab,
    pub settings_col_subtab: CollectionsSubTab,
    pub page_before_settings: Page,
    /// Whether the host's saved view has been put back (once, at the first `state` carrying it).
    pub view_restored: bool,
    /// The startup update check has been sent (or skipped because Settings turns it off).
    pub update_check_done: bool,
    /// When the active practice loop's settings last changed, to save them once the faders rest.
    pub practice_loop_save_at: Option<Instant>,
    /// Whether the Scale Guide was on screen at the last poll, to ask the engine for its view
    /// each time it comes into view (by the Jam tab, the sidebar or a restored view alike).
    pub scale_guide_was_visible: bool,
    /// Tier-2 startup requests (`start_deferred`) have been sent after the first `state` arrived.
    pub deferred_startup_sent: bool,
    /// Full `requestResourceLibrary` (usage index + disk stats) has been requested on demand.
    pub resource_library_usage_requested: bool,
    /// `getLocalIndexStatus` has been requested on demand when a library/picker view opened.
    pub local_index_status_requested: bool,
    /// `scaleGuide` catalog has been requested on demand when Scale Guide opened.
    pub scale_guide_catalog_requested: bool,
    /// The view last saved to the host, so a change is sent once.
    last_view_saved: Option<SavedRuneView>,

    // Drag-to-reorder state on signal chain & scenes
    pub dragging_node_id: Option<String>,
    pub chain_drag_start: Option<[f32; 2]>,
    pub chain_drag_bypass_armed: bool,
    pub preset_details_chain_scroll_x: f32,
    pub preset_details_chain_drag_origin: Option<(f32, f32)>,
    pub preset_details_chain_view_w: f32,
    pub drag_hover_target: Option<String>,
    pub scene_drag_hover: Option<(usize, bool)>,

    // EQ plot measured width & drag state
    pub eq_plot_width: f32,
    pub global_eq_plot_width: f32,
    pub eq_drag_state: Option<EqDragState>,

    // Performance: throttle telemetry-only repaints
    pub last_telemetry_paint: Instant,
    /// The widths of the wide control bar's left and right groups, as last laid out.
    pub control_bar_sides: [f32; 2],
    /// The window's width less the compact top bar's, as last laid out.
    pub compact_strip_inset: f32,

    // Last node for which we requested a frequency response / IR alignment
    pub last_response_node_id: String,
    pub last_response_sig: u64,
    /// The preset or the library may have changed since the last look for missing files.
    missing_check_due: bool,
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
    pub ts_publish_selected_tags: Vec<String>,
    pub sg_custom_prog_open: bool,
    pub sg_custom_prog_edit_id: Option<String>,
    pub sg_custom_prog_list: Vec<String>,
    pub sg_custom_prog_name: TextEdit,
    pub sg_custom_prog_chords: TextEdit,
    pub practice_eq_modal_open: bool,
    pub practice_loop_name: TextEdit,
    pub riff_save_tags: TextEdit,
    pub riff_save_tag_list: Vec<String>,
    pub riff_save_notes: TextEdit,
    pub blend_editor: Box<BlendEditorState>,
    pub composite_editor: Box<CompositeEditorState>,
    pub layout_designer: Box<LayoutDesignerState>,
    pub wasm_designer: Box<WasmDesignerState>,
    pub midi_add_target_open: bool,
    pub midi_add_target_scope: String, // "global" | "preset"
    pub midi_add_target_search: TextEdit,
    pub setlist_assign_pad: usize,
    pub resource_picker_for_cab_match: bool,

    // Confirmation dialog & Command Palette (Ctrl+K)
    pub confirm_modal: Option<ConfirmModalState>,
    /// A model or IR loaded from Models & IRs for a listen, with what its node held before.
    pub audition: Option<AuditionState>,
    /// A Models & IRs row being dragged: the floating chain strip offers the nodes that take it.
    pub dragging_library: Option<LibraryResourceDrag>,
    /// A preset card being dragged: setlist pads light up as drop targets.
    pub dragging_preset: Option<PresetDrag>,
    pub library_drop_hover: Option<String>,
    pub command_palette_open: bool,
    pub command_palette_query: TextEdit,
    pub command_palette_selected: usize,
    /// The query `command_palette_selected` was picked in: typing starts again from the top row.
    pub command_palette_selected_query: String,
    pub layout_prefs_hydrated: bool,
    pub audio_dropdown_open: Option<String>,
    pub looper_layer_rename_id: Option<String>,
    pub looper_layer_rename_edit: TextEdit,
    pub tones_local_tag_filter: String,
    pub tones_local_new_folder: TextEdit,
    pub tones_local_renaming_folder: Option<String>,
    /// The preset folder under the pointer, which shows its rename and delete buttons.
    pub tones_local_hover_folder: Option<String>,
    pub tones_local_rename_edit: TextEdit,
    pub tones_lib_tag_filter: String,
    /// What an applied saved filter asks for that the toolbar has no control for, shown as a chip.
    pub tones_lib_extra_filter: LibraryFilter,
    pub tones_lib_expanded_id: Option<String>,
    /// Library packs the user opened (or closed, when the pack starts open): pack key → open.
    pub tones_lib_pack_open: std::collections::HashMap<String, bool>,
    pub tones_lib_editing_id: Option<String>,
    pub tones_lib_edit_name: TextEdit,
    pub tones_lib_edit_tags: TextEdit,
    pub tones_lib_edit_category: TextEdit,
    pub tones_lib_status_filter: String,
    pub tones_lib_browse_dir: String,
    pub tones_lib_saved_filter_name: TextEdit,
    pub ts_pack_modal_open: bool,
    pub ts_pack_edit_id: String,
    pub ts_pack_title: TextEdit,
    pub ts_pack_desc: TextEdit,
    pub ts_profile_modal_open: bool,
    pub ts_profile_name: TextEdit,
    pub ts_profile_bio: TextEdit,
    pub ts_publish_pack_id: String,
    pub t3k_audio_file_path: TextEdit,
    pub t3k_audio_start_sec: f64,
    pub t3k_audio_end_sec: f64,
    pub pt_last_click_sec: Option<f64>,
    pub pt_editing_loop_idx: Option<usize>,
    pub pt_editing_loop_name: TextEdit,
    pub pt_editing_loop_start: TextEdit,
    pub pt_editing_loop_end: TextEdit,
    pub pt_pitch_fine: f64,
    pub riff_cap_pattern_type: String,
    pub jam_riff_cap_tab: usize,
    pub jam_riff_pattern_id: TextEdit,
    pub jam_riff_edit_adv_open: bool,
    pub jam_riff_bound_start: TextEdit,
    pub jam_riff_bound_end: TextEdit,
    pub sg_custom_deg_idx: usize,
    pub sg_custom_qual_idx: usize,
    pub tones_t3k_selected_models: HashSet<String>,
    pub jam_riff_tags_popover_open: bool,
    pub jam_riff_tag_search: TextEdit,
    pub jam_riff_selected_tags: HashSet<String>,
    pub jam_riff_edit_id: Option<String>,
    pub jam_riff_edit_categories: TextEdit,
    pub jam_riff_edit_favorite: bool,
    pub jam_riff_edit_used: bool,
    pub jam_riff_edit_song: TextEdit,
    pub jam_riff_edit_preset_id: String,
    pub jam_riff_export_rate: i32,
    /// Practice Tool project bar: the picked project, the name field, "Preset", and a recall
    /// waiting for its track to load (see practice_projects.rs).
    pub pt_project_sel: String,
    pub pt_project_name: crate::text_field::TextEdit,
    pub pt_project_include_preset: bool,
    pub pt_pending_project: Option<serde_json::Value>,
    pub pt_last_file: String,
    pub jam_riff_repeat: bool,
    pub setlist_effects_edit_mode: bool,
    pub setlist_dragging_pad: Option<usize>,
    pub tuner_ref_editing: bool,
    pub tuner_ref_edit: TextEdit,
    pub metronome_bpm_editing: bool,
    pub metronome_bpm_edit: TextEdit,
    pub riff_library_path_edit: TextEdit,
    pub settings_col_search: TextEdit,
    pub settings_col_namz_open: bool,
    pub settings_col_namz_path: TextEdit,
    pub last_seen_preset_saved_seq: u64,
    pub ts_auth_checked_sid: String,
    pub dynamic_widths: std::collections::HashMap<String, f32>,
    pub layout_fit: crate::ui::layout_view::LayoutFit,
    pub knob_edit_dummy: TextEdit,
    pub gate_learn_preset_id: String,
    pub last_spectrum_watch_key: String,
    pub pending_composite_edit_id: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresetFilter {
    All,
    Favorites,
    Factory,
    User,
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

impl SavedRuneView {
    fn to_json(self) -> serde_json::Value {
        serde_json::json!({
            "page": self.page.map(page_key),
            "tonesTab": self.tones_tab.map(TonesTab::as_usize),
            "jamSection": self.jam_section.map(JamSection::as_usize),
            "jamPracticeTab": self.jam_practice_tab.map(PracticeTab::as_usize),
            "settingsTab": self.settings_tab.map(SettingsTab::as_usize),
        })
    }

    /// The `rune` entry of a whole view state, if it has one.
    fn from_view_state(view: &serde_json::Value) -> Option<Self> {
        let rune = view.get("rune").filter(|v| v.is_object())?;
        Some(Self {
            page: rune.get("page").and_then(|v| v.as_str()).and_then(page_from_key),
            tones_tab: rune
                .get("tonesTab")
                .and_then(|v| v.as_u64())
                .map(TonesTab::from_u64_clamped),
            jam_section: rune
                .get("jamSection")
                .and_then(|v| v.as_u64())
                .map(JamSection::from_u64_clamped),
            jam_practice_tab: rune
                .get("jamPracticeTab")
                .and_then(|v| v.as_u64())
                .map(PracticeTab::from_u64_clamped),
            settings_tab: rune
                .get("settingsTab")
                .and_then(|v| v.as_u64())
                .map(SettingsTab::from_u64_clamped),
        })
    }
}

/// Fast header-only WAV duration probe so picking an audio file for Tone3000 Tone2Vec
/// auto-clamps the snippet end to the file's real length without reading audio payloads into RAM.
fn probe_wav_duration_secs(path: &str) -> Option<f64> {
    use std::io::{Read, Seek, SeekFrom};

    let mut file = std::fs::File::open(path).ok()?;
    let file_len = file.metadata().ok()?.len();

    if file_len < 44 {
        return None;
    }

    let mut riff = [0u8; 12];
    file.read_exact(&mut riff).ok()?;

    if &riff[0..4] != b"RIFF" || &riff[8..12] != b"WAVE" {
        return None;
    }

    let mut byte_rate = 0u32;
    let mut data_size = 0u32;
    let mut pos = 12u64;
    let mut hdr = [0u8; 8];

    while pos.checked_add(8).is_some_and(|end| end <= file_len) {
        if file.read_exact(&mut hdr).is_err() {
            break;
        }

        let size = u64::from(u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]));
        pos += 8;
        let padded = size.saturating_add(size & 1);

        if &hdr[0..4] == b"fmt " && size >= 12 {
            let mut fmt_head = [0u8; 12];

            if file.read_exact(&mut fmt_head).is_err() {
                break;
            }

            byte_rate = u32::from_le_bytes([fmt_head[8], fmt_head[9], fmt_head[10], fmt_head[11]]);
            let skip = padded.saturating_sub(12);

            if skip > 0 && file.seek(SeekFrom::Current(skip as i64)).is_err() {
                break;
            }
        } else {
            if &hdr[0..4] == b"data" {
                data_size = size.min(u64::from(u32::MAX)) as u32;
            }

            if padded > 0 && file.seek(SeekFrom::Current(padded as i64)).is_err() {
                break;
            }
        }

        pos = pos.saturating_add(padded);

        if byte_rate > 0 && data_size > 0 {
            break;
        }
    }

    if byte_rate > 0 && data_size > 0 {
        Some(f64::from(data_size) / f64::from(byte_rate))
    } else {
        None
    }
}

fn page_key(page: Page) -> &'static str {
    match page {
        Page::Chain => "chain",
        Page::Effect => "effect",
        Page::Tones => "tones",
        Page::Jam => "jam",
        Page::Setlist => "setlist",
        Page::Settings => "settings",
    }
}

fn page_from_key(key: &str) -> Option<Page> {
    Some(match key {
        "chain" => Page::Chain,
        "effect" => Page::Effect,
        "tones" => Page::Tones,
        "jam" => Page::Jam,
        "setlist" => Page::Setlist,
        _ => return None,
    })
}

mod chain_edits;
mod chord_ear;
mod confirm_and_filters;
mod dialog_pages;
#[cfg(test)]
mod dialog_tests;
mod escape;
mod fallback;
mod file_drop;
mod forms;
mod init;
mod jam_ui;
mod layout_designer_state;
mod leaving;
mod overlays_and_sync;
mod play_page;
#[cfg(test)]
mod play_tests;
mod poll;
mod poll_timers;
mod popovers_and_presets;
mod practice_ui;
pub(crate) mod preset_list;
mod resource_drop;
mod save_folders;
mod saving;
mod setlist_pads;
pub mod sharing;
#[cfg(test)]
mod tests;
mod tuner;
mod types;
mod ui_view;

pub use dialog_pages::{Destination, DialogPage, DialogPages};
use fallback::*;
pub use forms::OpenForm;
pub use jam_ui::JamUi;
pub use layout_designer_state::*;
pub use leaving::SaveFirst;
pub use practice_ui::{PracticeFader, numbered_loop_name};
pub use preset_list::{ChooserMenuFor, PresetFolderDrag, is_real_folder, offered_preset_tags};
pub use resource_drop::dropped_resource_type;
pub use save_folders::{SaveFolderChoices, save_folder_choices};
pub use setlist_pads::{StompPad, stomp_pads};
pub use types::*;

use crate::app_config;
use crate::assets::{Assets, resolve_ui_asset_root};
use crate::bridge::{EmbeddedHostLink, EngineBridge, EngineTransport};
use crate::i18n::{tr, tr_args};
use crate::model::*;
use crate::protocol::ProtocolClient;
use crate::saved_filters::{self, SavedFilter};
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
    /// Tiles (true) or cards, as the user picked for a compact window; it otherwise picks itself.
    pub compact_chain_tiles: Option<bool>,
    /// The window's width less the chain stage's, as last laid out.
    pub chain_stage_inset: f32,

    // Popovers, sheets & modals
    pub preset_chooser_open: bool,
    pub preset_chooser_tab: PresetChooserTab,
    pub preset_chooser_folder: String, // ""=All, "__recents__", "__favorites__", or folder id
    pub preset_search: TextEdit,
    pub preset_new_folder_name: TextEdit,
    pub new_preset_menu_open: bool,
    pub preset_extra_menu_open: bool,
    pub save_preset_modal_open: bool,
    pub save_preset_as_mode: bool,
    pub save_preset_name: TextEdit,
    pub save_preset_category: String,
    pub save_preset_desc: TextEdit,
    pub save_preset_tags: TextEdit,
    pub save_preset_selected_tags: HashSet<String>,
    pub save_preset_folder_id: String,
    pub save_preset_folder_open: bool,
    /// The folders the save dialog offers: (id, name, depth).
    pub save_preset_folders: Vec<(String, String, usize)>,
    pub save_preset_designed_peak: Option<f64>,
    /// Playing presets being saved, and what was asked for before that.
    pub leaving: Option<Box<leaving::Leaving>>,
    /// The message that offers Undo, and what that does. It holds while the message is up.
    pub undo_toast: Option<(String, ConfirmAction)>,
    /// The saved loop to open once the one playing is saved.
    pub open_loop_once_saved: String,
    /// What each form held when it was filled, by which closing it knows whether to ask.
    form_was: std::collections::HashMap<OpenForm, String>,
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
    /// The saved mix the open "Edit Multi-Rig" dialog updates; none for a new one.
    pub multi_rig_save_id: Option<String>,
    pub multi_rig_save_name: TextEdit,
    pub multi_rig_save_desc: TextEdit,
    pub multi_rig_save_tags: TextEdit,
    pub multi_rig_save_selected_tags: HashSet<String>,
    pub midi_edit_slot_id: Option<String>,
    pub midi_edit_label: TextEdit,
    pub midi_edit_address: TextEdit,
    pub input_mode_flyout_open: bool,
    pub gate_settings_flyout_open: bool,
    /// Whether the gate's further settings show, as they were left.
    pub gate_more_open: bool,
    pub output_status_flyout_open: bool,
    pub bpm_popover_open: bool,
    pub demo_clip_menu_open: bool,
    /// Auto Record's flyout, on the footer's Rec button.
    pub record_menu_open: bool,
    pub tuner_modal_open: bool,
    pub metronome_modal_open: bool,
    pub midi_modal_open: bool,
    pub midi_modal_tab: MidiModalTab,
    pub looper_strip_open: bool,
    pub looper_layers_open: bool,
    pub looper_projects_open: bool,
    pub looper_options_open: bool,
    pub looper_export_open: bool,
    pub looper_title_edit: TextEdit,
    pub last_looper_project_sig: String,
    /// What the engine was last told the looper's feature flag is (sync_looper_enabled).
    pub looper_enabled_sent: Option<bool>,
    pub watching_audio_levels: bool,
    pub effect_presets_menu_open: bool,
    pub effect_preset_save_name: TextEdit,
    pub effect_preset_pick: crate::ui::effect_presets::EffectPresetPick,
    pub effect_dsp_drawer_open: bool,
    pub effect_rename_node_id: Option<String>,
    pub effect_rename_edit: TextEdit,
    pub scene_rename_id: Option<String>,
    pub scene_rename_edit: TextEdit,
    pub ir_slot_drawer_open: bool,
    /// Whose list the IR Cabinet's IR list shows: 0 for IR A's, 1 for IR B's.
    pub ir_list_source: usize,
    /// What the IR alignment's waveforms show while they are dragged: start and span in ms.
    pub ir_align_view: Option<(f64, f64)>,
    pub effect_picker: Option<PickerTarget>,
    pub picker_category: String,
    pub picker_search: TextEdit,
    pub resource_picker: Option<ResourcePickerState>,
    pub resource_search: TextEdit,
    pub context_menu: Option<ContextMenuState>,
    pub enum_menu: Option<crate::ui::enum_picker::EnumMenuState>,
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
    pub dsp_ceiling_edit: TextEdit,
    pub dsp_cal_edit: TextEdit,
    pub looper_offset_edit: TextEdit,
    pub tones_local_setlist_open: bool,
    /// The same on a phone, where it is closed until asked for.
    pub phone_setlist_open: bool,
    pub tones_t3k_mode: T3kMode,
    pub tones_t3k_search: TextEdit,
    pub tones_t3k_category: String,
    pub tones_t3k_sort: String,
    /// Pictures still to be asked for, and how many are on their way.
    pub images_waiting: Vec<String>,
    pub images_out: usize,
    /// Tones > Library and the model/IR dialog's Library tab.
    pub lib_ui: crate::ui::library::LibraryUi,
    pub tones_lib_search: TextEdit,
    pub tones_lib_selected: std::collections::HashSet<String>,
    /// The chooser has just opened and has yet to scroll to the active preset.
    pub preset_chooser_reveal: bool,
    pub preset_chooser_menu: Option<(ChooserMenuFor, f32, f32)>,
    /// The open folder the engine last told of, or was last told.
    pub chooser_folder_seen: String,
    /// The preset New made last, once it is listed.
    pub adopted_preset: String,
    /// The tags a preset must all have to be listed; none lists any.
    pub preset_chooser_tags: std::collections::HashSet<String>,
    pub resource_picker_tab: ResourcePickerTab,
    pub ir_drawer_search: TextEdit,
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
    pub page_before_settings: Page,
    pub page_before_tuner: Page,
    /// Whether the engine was asked to listen for the tuner, and has not been told to stop.
    pub(super) tuner_running: bool,
    /// The startup update check has been sent (or skipped because Settings turns it off).
    pub update_check_done: bool,
    /// `show_beta_notice_once` has looked, this session.
    pub beta_notice_checked: bool,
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
    ui_view: ui_view::UiViewSync,

    // Drag-to-reorder state on signal chain & scenes
    pub dragging_node_id: Option<String>,
    pub chain_drag_start: Option<[f32; 2]>,
    pub chain_drag_bypass_armed: bool,
    pub preset_details_chain_scroll_x: f32,
    pub preset_details_chain_drag_origin: Option<(f32, f32)>,
    pub preset_details_chain_view_w: f32,
    pub drag_hover_target: Option<String>,
    pub scene_drag_hover: Option<(usize, bool)>,

    pub eq_drag_state: Option<EqDragState>,
    /// The band last tapped in an EQ, by node id, `geq` or `pteq`: its Q handles show, and its
    /// controls too while the EQ has more than four bands.
    pub eq_picked_bands: BTreeMap<String, usize>,

    // Performance: throttle telemetry-only repaints
    pub last_telemetry_paint: Instant,
    /// The widths of the wide control bar's left and right groups, as last laid out.
    pub control_bar_sides: [f32; 2],
    /// The window's width less the compact top bar's, as last laid out.
    pub compact_strip_inset: f32,
    pub dialog_page_state: DialogPages,
    /// How far down the app was last laid out: above the window while it makes room for the
    /// on-screen keyboard.
    pub app_top: f32,
    /// What the system's bars, buttons and cut-outs cover at the window's edges, as of the last view:
    /// top, right, bottom, left.
    pub safe_area: std::cell::Cell<[f32; 4]>,

    // Last node for which we requested a frequency response / IR alignment
    pub last_response_node_id: String,
    pub last_response_sig: u64,
    /// The preset or the library may have changed since the last look for missing files.
    missing_check_due: bool,
    pub last_ir_align_sig: String,
    pub lease_last_renew: Instant,
    pub gate_learn_applied_sig: String,
    pub enum_picker_search: TextEdit,
    pub enum_picker_group: String,
    /// The flyout has just opened, and has yet to scroll to the current choice.
    pub enum_picker_scroll_due: bool,
    /// The multi-band crossover under a drag.
    pub active_crossover: Option<usize>,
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
    pub ts_publish_selected_tags: Vec<String>,
    pub sg_custom_prog_open: bool,
    pub sg_custom_prog_edit_id: Option<String>,
    pub sg_custom_prog_list: Vec<String>,
    pub sg_custom_prog_name: TextEdit,
    pub sg_custom_prog_chords: TextEdit,
    pub practice_eq_modal_open: bool,
    pub riff_save_tags: TextEdit,
    pub riff_save_tag_list: Vec<String>,
    pub riff_save_notes: TextEdit,
    pub blend_editor: Box<BlendEditorState>,
    pub composite_editor: Box<CompositeEditorState>,
    pub layout_designer: Box<LayoutDesignerState>,
    pub wasm_designer: Box<WasmDesignerState>,
    pub midi_add_target_open: bool,
    /// "What is sent to your MIDI device" is unfolded.
    pub midi_output_open: bool,
    pub midi_target_search: TextEdit,
    pub midi_all_effects_open: bool,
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
    pub ts_pack_modal_open: bool,
    pub ts_pack_edit_id: String,
    pub ts_pack_title: TextEdit,
    pub ts_pack_desc: TextEdit,
    pub ts_profile_name: TextEdit,
    pub ts_profile_bio: TextEdit,
    pub ts_publish_pack_id: String,
    pub t3k_audio_start_sec: f64,
    pub t3k_audio_end_sec: f64,
    pub pt_editing_loop_idx: Option<usize>,
    pub pt_editing_loop_name: TextEdit,
    pub pt_editing_loop_start: TextEdit,
    pub pt_editing_loop_end: TextEdit,
    pub jam_riff_edit_adv_open: bool,
    pub sg_custom_deg_idx: usize,
    pub sg_custom_qual_idx: usize,
    pub tones_t3k_selected_models: HashSet<String>,
    pub jam_riff_selected_tags: HashSet<String>,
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
    /// Whether it opened by itself, as the last project does on the first visit.
    pub pt_pending_by_itself: bool,
    /// The project opened without its preset, and the preset there was then: while that one is
    /// played, saving the project keeps its own.
    pub pt_opened_without_preset: Option<(String, String)>,
    /// `PracticeToolState::file_generation` when the project bar last looked.
    pub pt_last_file: u64,
    pub jam_riff_repeat: bool,
    pub setlist_effects_edit_mode: bool,
    pub setlist_dragging_pad: Option<usize>,
    pub tuner_ref_edit: TextEdit,
    /// The metronome window's own tempo field; `metronome_bpm_edit` is the footer's.
    pub metronome_bpm_field: TextEdit,
    pub metronome_bpm_edit: TextEdit,
    pub riff_library_path_edit: TextEdit,
    pub collection_search: TextEdit,
    pub namz_import_open: bool,
    /// Whether a library export takes every resource, not only those the presets use.
    pub library_export_all: bool,
    pub namz_import_path: TextEdit,
    pub last_seen_preset_saved_seq: u64,
    pub ts_auth_checked_sid: String,
    pub sharing: Box<sharing::SharingUi>,
    pub dynamic_widths: std::collections::HashMap<String, f32>,
    pub layout_fit: crate::ui::layout_view::LayoutFit,
    pub stage_zoom: Box<crate::ui::stage_zoom::StageZoom>,
    pub knob_edit_dummy: TextEdit,
    pub gate_learn_preset_id: String,
    pub last_spectrum_watch_key: String,
    pub pending_composite_edit_id: Option<String>,
    pub jam_ui: JamUi,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresetFilter {
    All,
    Factory,
    User,
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

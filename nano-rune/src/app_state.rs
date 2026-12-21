#![allow(dead_code)]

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

#[derive(Clone, Debug)]
pub enum PendingPresetAction {
    LoadPreset(String),
    LoadPresetWithScene(String, String),
    PreviewCommunityItem(String, String),
    StepPreset(i32),
    RandomPreset,
    NewPreset(String),
    TrailNav(usize),
    LoadComposite(String),
    SelectSetlistCursor(usize),
}

/// The payload a Models & IRs row carries while dragged onto the chain.
#[derive(Clone, Debug)]
pub struct LibraryResourceDrag {
    pub resource_type: String,
    pub library_id: String,
    pub file_path: String,
    pub name: String,
    pub category: String,
    pub indexed_only: bool,
}

/// The payload a Your Presets card carries while dragged onto a setlist pad.
#[derive(Clone, Debug)]
pub struct PresetDrag {
    pub preset_id: String,
    pub name: String,
}

/// Payload for dragging an assigned setlist pad onto another pad to move/swap it.
#[derive(Clone, Debug)]
pub struct SetlistPadDrag {
    pub bank_id: String,
    pub from_index: usize,
    pub preset_id: String,
    pub name: String,
}

/// Models & IRs audition (WebView signalPath/resourceAudition.ts): ▶ loads a row into its node,
/// and a bar keeps it, puts back what was there, or steps to the list's neighbours.
#[derive(Clone, Debug)]
pub struct AuditionState {
    pub preset_id: String,
    pub node_id: String,
    pub node_label: String,
    pub resource_type: String,
    /// What the slot held before the first listen; both empty is an empty slot.
    pub original_id: String,
    pub original_path: String,
    pub current_key: String,
    pub current_name: String,
}

#[derive(Clone, Debug)]
pub enum ConfirmAction {
    /// Download these missing TONE3000 models again, under their library ids.
    DownloadMissingModels(Vec<crate::model_ext::MissingResource>),
    DeletePreset(String),
    DeleteScene(String),
    DeleteRiff(String),
    DeletePracticeProject(String),
    DeletePracticeLoop(usize),
    DeletePracticeLink(String),
    OverwritePracticeProject,
    BrowsePracticeFile,
    DeleteFolder(String),
    /// Take a model/IR folder (by path) off the library's list; its files stay on disk.
    RemoveLibraryFolder(String),
    /// A saved library filter, by name.
    DeleteSavedFilter(String),
    DeleteLibraryResource(String, String), // (resource_type, resource_id)
    /// Several library entries at once (the bulk bar), as (resource_type, resource_id).
    DeleteLibraryResources(Vec<(String, String)>),
    /// "Remove unused": the app-stored models and IRs; the engine keeps any that are in use.
    CleanupUnusedResources(Vec<(String, String)>),
    DeleteSetlistBank(String),
    ClearSetlistPad(String, usize),
    OverwriteSetlistPad(String, usize, String, String), // (bank_id, index, preset_id, preset_name)
    ClearLooper,
    LoadLooperProject(String),
    DeleteLooperProject(String),
    DeleteCommunityItem(String),
    UninstallCommunityPack(String, String), // (id, title)
    DeleteBlend(String),
    DeleteComposite(String),
    DeleteLayout(String, String, String), // (effect_type, layout_id, blend_id)
    DeleteCustomEffect(String),
    DeleteEffectPreset(String, String),            // (effect_type, preset_id)
    OverwriteEffectPreset(String, String, String), // (effect_type, name, node_id)
    DeleteInputLevellingProfile(String),
    Noop,
    RenamePresetFolder(String),
    DeleteMultiRigPreset(String),
    DeleteScaleProgression(String),
    DeleteMidiSlot(String),
    DeleteLooperLayer(String),
    DiscardBlendEditor,
    DiscardCompositeEditor,
    DiscardLayoutDesigner,
    ResetLayoutDesigner,
    DiscardRiffEdit,
}

impl ConfirmAction {
    /// Whether it takes something away for good; its button is drawn as a warning.
    pub fn is_destructive(&self) -> bool {
        !matches!(
            self,
            Self::DownloadMissingModels(..)
                | Self::OverwriteSetlistPad(..)
                | Self::OverwriteEffectPreset(..)
                | Self::OverwritePracticeProject
                | Self::BrowsePracticeFile
                | Self::LoadLooperProject(..)
                | Self::RenamePresetFolder(..)
                | Self::Noop
        )
    }
}

#[derive(Clone, Debug)]
pub struct ConfirmModalState {
    pub title: String,
    pub message: String,
    pub confirm_label: String,
    pub action: ConfirmAction,
    pub danger: bool,
    pub alert_only: bool,
    pub prompt: Option<(String, TextEdit)>,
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

/// One entry of a [`DropdownMenu`]: a pickable row, or a group heading when `header` is set.
#[derive(Clone, Debug, Default)]
pub struct DropdownItem {
    pub label: String,
    pub header: bool,
    pub selected: bool,
    pub disabled: bool,
    pub icon: Option<String>,
    pub subtitle: Option<String>,
}

impl DropdownItem {
    pub fn new(label: impl Into<String>, selected: bool) -> Self {
        Self {
            label: label.into(),
            header: false,
            selected,
            disabled: false,
            icon: None,
            subtitle: None,
        }
    }
    pub fn header(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            header: true,
            selected: false,
            disabled: false,
            icon: None,
            subtitle: None,
        }
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn with_icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }
    pub fn with_subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }
    pub fn is_pickable(&self) -> bool {
        !self.header && !self.disabled
    }
}

/// The open list of a `widgets::dropdown` (the WebView's `<select>`), drawn above everything,
/// under its trigger. `on_pick` gets the index into `items`.
pub struct DropdownMenu {
    pub key: String,
    pub anchor: [f32; 4],
    pub items: Vec<DropdownItem>,
    pub highlighted: Option<usize>,
    pub on_pick: std::rc::Rc<dyn Fn(&mut AppState, usize)>,
}

impl DropdownMenu {
    pub fn initial_highlight(items: &[DropdownItem]) -> Option<usize> {
        items
            .iter()
            .position(|it| it.selected && it.is_pickable())
            .or_else(|| items.iter().position(|it| it.is_pickable()))
    }

    pub fn move_highlight(&mut self, delta: isize) {
        let pickable: Vec<usize> = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(i, it)| it.is_pickable().then_some(i))
            .collect();

        if pickable.is_empty() {
            self.highlighted = None;
            return;
        }

        let cur_pos = self.highlighted.and_then(|h| pickable.iter().position(|&i| i == h));

        let next_pos = match cur_pos {
            Some(pos) => ((pos as isize + delta).rem_euclid(pickable.len() as isize)) as usize,
            None => {
                if delta >= 0 {
                    0
                } else {
                    pickable.len() - 1
                }
            }
        };

        self.highlighted = Some(pickable[next_pos]);
    }

    pub fn jump_first(&mut self) {
        self.highlighted = self.items.iter().position(|it| it.is_pickable());
    }

    pub fn jump_last(&mut self) {
        self.highlighted = self.items.iter().rposition(|it| it.is_pickable());
    }

    pub fn jump_typeahead(&mut self, ch: char) -> bool {
        let lower = ch.to_ascii_lowercase();
        let n = self.items.len();

        if n == 0 {
            return false;
        }

        let start = self.highlighted.map(|h| (h + 1) % n).unwrap_or(0);

        for offset in 0..n {
            let idx = (start + offset) % n;
            let it = &self.items[idx];

            if it.is_pickable() && it.label.chars().next().is_some_and(|c| c.to_ascii_lowercase() == lower) {
                self.highlighted = Some(idx);
                return true;
            }
        }

        false
    }
}

/// Top-level application state owned by Rune's `Runtime<AppState>`.
#[derive(Default)]
pub struct PracticeTabSync {
    pub viewport: Option<[f32; 4]>,
    pub scroll_viewport: Option<[f32; 4]>,
    pub last_bounds_sig: String,
    pub last_loaded_gen: u64,
    pub last_track_idx: usize,
    pub last_staves: String,
    pub last_pos_ms: i64,
    pub last_playing: bool,
}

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
    pub preset_chooser_tab: usize,     // 0=Presets, 1=Multi-Rig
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
    pub preset_details_id: Option<String>,
    pub theme_flyout_open: bool,
    pub controls_sheet_open: bool,
    pub options_sheet_open: bool,
    pub global_eq_open: bool,
    pub input_levelling_flyout_open: bool,
    pub input_levelling_tab: usize, // 0=Levelling, 1=Pickup Match
    pub input_levelling_modal_open: bool,
    pub input_levelling_name: TextEdit,
    pub input_levelling_desc: TextEdit,
    pub pickup_guitar_name: TextEdit,
    pub pickup_custom_open: bool,
    pub preset_details_scene_idx: usize,
    pub community_detail_scene_idx: usize,
    pub multi_rig_save_desc: TextEdit,
    pub multi_rig_save_tags: TextEdit,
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
    pub midi_modal_tab: usize, // 0=Mappings, 1=Keyboard, 2=MIDI Log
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
    pub t3k_creators_scroll_offset: usize,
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
    pub tones_tab: usize,               // 0=Community, 1=Your Presets, 2=TONE3000, 3=Library
    pub tones_community_section: usize, // 0=Presets, 1=Packs, 2=Installed, 3=My Content
    pub tones_community_search: TextEdit,
    pub tones_community_search_executed: String,
    pub tones_community_search_last_seen: String,
    pub tones_community_search_changed_at: Option<Instant>,
    /// One-shot focus target applied on next layout so inline renames and prompt dialogs
    /// immediately accept typing and Enter without requiring a click first.
    pub pending_focus_key: Option<String>,
    pub tones_community_list_view: bool,
    pub tones_local_folder: String,
    pub tones_local_search: TextEdit,
    pub tones_local_filter: PresetFilter,
    pub tones_local_sort_rating: bool,
    /// The list of places to look in Models & IRs, opened from its toolbar in the compact layout.
    pub tones_lib_places_open: bool,
    pub tones_local_setlist_open: bool,
    pub tones_t3k_mode: usize, // 0=Discover, 1=Search, 2=Favourites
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
    pub resource_picker_tab: usize, // 0=Library (consolidated with Folders rail), 1=TONE3000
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
    pub rp_folder_filter: String,
    pub rp_expanded_id: Option<String>,
    pub rp_pack_open: std::collections::HashMap<String, bool>,
    pub rp_editing_meta_id: Option<String>,
    pub rp_edit_name: TextEdit,
    pub rp_edit_tags: TextEdit,
    pub rp_edit_category: TextEdit,
    pub rp_t3k_mode: usize, // 0=Browse, 1=Favourites
    pub rp_t3k_category: String,
    pub rp_t3k_sort: String,
    pub rp_t3k_expanded_tone_id: Option<String>,
    pub rp_t3k_detail_tab: usize, // 0=Models, 1=Details
    pub rp_t3k_sig: String,

    // Jam panel state
    pub jam_section: usize, // 0=Backing Search, 1=Backing Favs, 2=Scale Guide, 3=Riff Library, 4=Practice Tool
    pub jam_backing_search: TextEdit,
    pub jam_practice_tab: usize, // 0=Loops, 1=Tablature, 2=Stems & Beat, 3=Links
    pub pt_mix_open: bool,
    pub jam_practice_link_title: TextEdit,
    pub jam_practice_link_url: TextEdit,
    pub jam_riff_search: TextEdit,
    pub jam_riff_filter: usize, // 0=All, 1=Favourites, 2=Unused
    pub jam_riff_capture_open: bool,
    pub jam_riff_save_title: TextEdit,

    // Setlist / Performance Pads state
    /// The bank whose name is being edited: an existing bank's id, or the id Add Bank gave the
    /// bank it created. Its editor shows only on that bank (`setlist_bank_editor_open`).
    pub setlist_editing_bank: Option<String>,
    pub setlist_bank_name_edit: TextEdit,

    // Settings panel state
    pub settings_tab: usize, // 0=General, 1=Audio&MIDI, 2=DSP Perf, 3=UI, 4=Collections, 5=Help
    pub settings_perf_subtab: usize, // 0=Diagnostics, 1=Processing, 2=Levels & Switching
    pub settings_ui_subtab: usize, // 0=Interface, 1=Features
    pub settings_col_subtab: usize, // 0=Composites, 1=Blends, 2=Layouts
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
    pub last_input_mode_rect: Option<[f32; 4]>,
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
    pub sg_custom_prog_name: TextEdit,
    pub sg_custom_prog_chords: TextEdit,
    pub practice_eq_modal_open: bool,
    pub practice_loop_name: TextEdit,
    pub riff_save_tags: TextEdit,
    pub riff_save_tag_list: Vec<String>,
    pub riff_save_notes: TextEdit,
    pub blend_editor_open: bool,
    pub blend_editor_draft: crate::model_ext::BlendDefinition,
    pub blend_editor_name: TextEdit,
    pub blend_editor_search: TextEdit,
    pub blend_editor_columns: Vec<String>,
    pub blend_editor_pack_filter: String,
    pub blend_editor_try_active: bool,
    pub blend_editor_try_values: std::collections::BTreeMap<String, f64>,
    pub composite_editor_open: bool,
    pub composite_editor_id: String,
    pub composite_editor_name: TextEdit,
    pub composite_editor_category: String,
    pub composite_editor_desc: TextEdit,
    pub composite_editor_author: TextEdit,
    pub composite_editor_tags: TextEdit,
    pub composite_editor_show_advanced: bool,
    pub composite_editor_selected_param: Option<usize>,
    pub composite_editor_selected_res: Option<usize>,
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
    pub layout_designer_bg_grad: TextEdit,
    pub layout_designer_bg_image_id: String,
    pub layout_designer_use_default: bool,
    pub layout_designer_preview: bool,
    pub layout_designer_zoom: f32,
    pub layout_designer_shadow_enabled: bool,
    pub layout_designer_scaling_mode: String,
    pub layout_designer_controls: Vec<(String, f32, f32, String)>, // (paramKey, x, y, type)
    pub layout_designer_overlays: Vec<crate::layouts::LayoutOverlay>,
    pub layout_designer_text_labels: Vec<crate::layouts::LayoutTextLabel>,
    pub layout_designer_selected_kind: String, // "control" | "overlay" | "label"
    pub layout_designer_selected_idx: Option<usize>,
    pub layout_designer_img_picker_open: bool,
    pub layout_designer_img_target: String, // "background" | "knob" | "overlay"
    pub layout_designer_img_cat: String,
    pub layout_designer_saving: bool,
    pub layout_designer_save_error: String,
    pub layout_designer_label_text_edit: TextEdit,
    pub wasm_designer_open: bool,
    pub wasm_designer_node_id: String,
    pub wasm_designer_name: TextEdit,
    pub wasm_designer_category: String,
    pub wasm_designer_desc: TextEdit,
    pub wasm_designer_tags: TextEdit,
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
    pub command_palette_run_selected: bool,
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
    pub tones_lib_tag_filters: Vec<String>,
    pub tones_lib_last_selected_idx: Option<usize>,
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
    pub pt_pitch_fine: f64,
    pub riff_cap_pattern_type: String,
    pub riff_cap_click_vol_db: f64,
    pub sg_custom_deg_idx: usize,
    pub sg_custom_qual_idx: usize,
    pub tones_t3k_selected_models: HashSet<String>,
    pub jam_riff_tag_filter: String,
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
    pub knob_edit_dummy: TextEdit,
    pub gate_learn_preset_id: String,
    pub last_spectrum_watch_key: String,
    pub multi_rig_save_name: TextEdit,
    pub blend_new_param_key: String,
    pub layout_designer_undo: Vec<Vec<(String, f32, f32, String)>>,
    pub layout_designer_redo: Vec<Vec<(String, f32, f32, String)>>,
    pub layout_designer_snap_grid: bool,
    pub layout_designer_base_json: Option<serde_json::Value>,
    pub pending_composite_edit_id: Option<String>,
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

    /// An engine-less state for unit tests (empty client state, nothing sent anywhere).
    #[cfg(test)]
    pub(crate) fn for_tests() -> Self {
        Self::from_transport(PathBuf::new(), None, false)
    }

    /// An engine-less state seeded with the built-in demo rig and presets for headless UI tests.
    #[cfg(test)]
    pub(crate) fn for_ui_tests() -> Self {
        Self::from_transport(PathBuf::new(), None, true)
    }

    fn from_transport(asset_root: PathBuf, bridge: Option<EngineTransport>, pump_sync: bool) -> Self {
        let has_bridge = bridge.is_some();
        let mut proto = ProtocolClient::new(bridge);
        let mut client = Box::<ClientState>::default();

        let mut deferred_startup_sent = false;

        if has_bridge {
            proto.start();

            if pump_sync {
                // Pump briefly so initial state (presets, catalog, active preset) arrives before frame 1
                // (crucial for deterministic headless `--snap` rendering!).
                let start = Instant::now();

                while start.elapsed() < std::time::Duration::from_millis(1200) {
                    proto.drain(&mut client);

                    if client.have_state && client.active_preset.is_some() && !client.catalog.is_empty() {
                        if !deferred_startup_sent {
                            deferred_startup_sent = true;
                            proto.start_deferred();
                        }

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

        let mut app = Self {
            client,
            proto,
            assets,
            live_levels: Default::default(),
            signal_flow: Default::default(),
            tuner_puck_offset: rune::Live::new([0.0, 0.0]),
            tuner_puck_snapped: std::cell::Cell::new(false),
            rehearsal: Default::default(),
            preset_list_opened: None,
            preset_rows_ahead: false,
            last_automation_key: None,
            text_focused: false,
            knob_nudge: false,
            wheel_turn: None,
            scale_guide_listen_sent: None,
            page: Page::Chain,
            viewport: [1280.0, 820.0],
            selected_node_id,
            pending_select_new_node: None,
            effect_tab_advanced: false,
            controls_collapsed: false,
            chain_collapsed: false,
            chain_wrap: true,
            chain_icons_mode: false,
            chain_area_height: 150.0,
            chain_size_chosen: false,
            chain_shown: std::cell::Cell::new((false, 150.0)),
            chain_stage_inset: 0.0,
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
            preset_details_id: None,
            theme_flyout_open: false,
            controls_sheet_open: false,
            options_sheet_open: false,
            global_eq_open: false,
            input_levelling_flyout_open: false,
            input_levelling_tab: 0,
            input_levelling_modal_open: false,
            input_levelling_name: TextEdit::new(""),
            input_levelling_desc: TextEdit::new(""),
            pickup_guitar_name: TextEdit::new(""),
            pickup_custom_open: false,
            preset_details_scene_idx: 0,
            community_detail_scene_idx: 0,
            multi_rig_save_desc: TextEdit::new(""),
            multi_rig_save_tags: TextEdit::new(""),
            midi_edit_slot_id: None,
            midi_edit_label: TextEdit::new(""),
            midi_edit_address: TextEdit::new(""),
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
            looper_title_edit: TextEdit::new(tr("common.untitledLoop")),
            last_looper_project_sig: String::new(),
            looper_enabled_sent: None,
            watching_audio_levels: false,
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
            dropdown: None,
            anchor_rects: std::collections::HashMap::new(),
            sg_setup_open: false,
            community_autoloaded: false,
            t3k_autoloaded: false,
            t3k_discover_hero_idx: 0,
            t3k_creator_filter: None,
            t3k_desc_expanded: false,
            t3k_creators_scroll_offset: 0,
            t3k_autoselected_tone_id: String::new(),
            tones_local_setlist_synced: false,
            pt_last_project_restored: false,
            backing_autoloaded: false,
            backing_player_open: false,
            backing_player_minimized: false,
            backing_player_pos: [-1.0, -1.0],
            backing_player_viewport: None,
            last_yt_player_sig: String::new(),
            practice_tab_sync: Box::new(PracticeTabSync::default()),
            midi_learn_menu: None,
            chain_mixer_view: false,
            tones_tab: 1, // Default to Your Presets (always populated locally)
            tones_community_section: 0,
            tones_community_search: TextEdit::new(""),
            tones_community_search_executed: String::new(),
            tones_community_search_last_seen: String::new(),
            tones_community_search_changed_at: None,
            pending_focus_key: None,
            tones_community_list_view: false,
            tones_local_folder: String::new(),
            tones_local_search: TextEdit::new(""),
            tones_local_filter: PresetFilter::All,
            tones_local_sort_rating: false,
            tones_lib_places_open: false,
            tones_local_setlist_open: false,
            tones_t3k_mode: 0,
            tones_t3k_search: TextEdit::new(""),
            tones_t3k_category: "all".to_string(),
            tones_t3k_sort: "popular".to_string(),
            tones_lib_source: "all".to_string(),
            tones_lib_kind: "all".to_string(),
            tones_lib_favorites_only: false,
            tones_lib_source_filter: "any".to_string(),
            tones_lib_creator_filter: String::new(),
            tones_lib_search: TextEdit::new(""),
            tones_lib_bulk_tag: TextEdit::new(""),
            tones_lib_arch: "any".to_string(),
            tones_lib_sort: "name".to_string(),
            tones_lib_page: 0,
            tones_lib_selected: std::collections::HashSet::new(),
            tones_presets_page: 0,
            preset_chooser_page: 0,
            preset_chooser_tags: std::collections::HashSet::new(),
            resource_picker_tab: 0,
            resource_picker_index_sig: String::new(),
            ir_drawer_search: TextEdit::new(""),
            rp_source: "all".to_string(),
            rp_browse_dir: String::new(),
            rp_places_open: false,
            rp_favorites_only: false,
            rp_tag_filter: String::new(),
            rp_creator_filter: String::new(),
            rp_source_filter: "any".to_string(),
            rp_status_filter: "all".to_string(),
            rp_sort: "name".to_string(),
            rp_arch_filter: "any".to_string(),
            rp_index_limit: 120,
            rp_folder_filter: String::new(),
            rp_expanded_id: None,
            rp_pack_open: std::collections::HashMap::new(),
            rp_editing_meta_id: None,
            rp_edit_name: TextEdit::new(""),
            rp_edit_tags: TextEdit::new(""),
            rp_edit_category: TextEdit::new(""),
            rp_t3k_mode: 0,
            rp_t3k_category: "all".to_string(),
            rp_t3k_sort: "popular".to_string(),
            rp_t3k_expanded_tone_id: None,
            rp_t3k_detail_tab: 0,
            rp_t3k_sig: String::new(),
            jam_section: 2, // Default to Scale Guide (interactive fretboard ready immediately)
            jam_backing_search: TextEdit::new("backing track"),
            jam_practice_tab: 0,
            pt_mix_open: false,
            jam_practice_link_title: TextEdit::new(""),
            jam_practice_link_url: TextEdit::new(""),
            jam_riff_search: TextEdit::new(""),
            jam_riff_filter: 0,
            jam_riff_capture_open: false,
            jam_riff_save_title: TextEdit::new(tr("common.newRiff")),
            setlist_editing_bank: None,
            setlist_bank_name_edit: TextEdit::new(""),
            settings_tab: 0,
            settings_perf_subtab: 0,
            settings_ui_subtab: 0,
            settings_col_subtab: 0,
            page_before_settings: Page::Chain,
            view_restored: false,
            update_check_done: false,
            practice_loop_save_at: None,
            scale_guide_was_visible: false,
            deferred_startup_sent,
            resource_library_usage_requested: false,
            local_index_status_requested: false,
            scale_guide_catalog_requested: false,
            last_view_saved: None,
            dragging_node_id: None,
            chain_drag_start: None,
            chain_drag_bypass_armed: false,
            preset_details_chain_scroll_x: 0.0,
            preset_details_chain_drag_origin: None,
            preset_details_chain_view_w: 0.0,
            drag_hover_target: None,
            scene_drag_hover: None,
            eq_plot_width: 0.0,
            global_eq_plot_width: 0.0,
            eq_drag_state: None,
            last_telemetry_paint: Instant::now(),
            last_input_mode_rect: None,
            control_bar_sides: [322.0, 300.0],
            compact_strip_inset: 0.0,
            last_response_node_id: String::new(),
            last_response_sig: 0,
            missing_check_due: true,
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
            ts_publish_selected_tags: Vec::new(),
            sg_custom_prog_open: false,
            sg_custom_prog_name: TextEdit::new(""),
            sg_custom_prog_chords: TextEdit::new(""),
            practice_eq_modal_open: false,
            practice_loop_name: TextEdit::new(tr("app.verse1")),
            riff_save_tags: TextEdit::new(""),
            riff_save_tag_list: Vec::new(),
            riff_save_notes: TextEdit::new(""),
            blend_editor_open: false,
            blend_editor_draft: crate::model_ext::BlendDefinition::default(),
            blend_editor_name: TextEdit::new(tr("app.myNamBlend")),
            blend_editor_search: TextEdit::new(""),
            blend_editor_columns: vec!["gain".to_string()],
            blend_editor_pack_filter: String::new(),
            blend_editor_try_active: false,
            blend_editor_try_values: std::collections::BTreeMap::new(),
            composite_editor_open: false,
            composite_editor_id: String::new(),
            composite_editor_name: TextEdit::new(tr("app.myCompositeEffect")),
            composite_editor_category: "channel".to_string(),
            composite_editor_desc: TextEdit::new(""),
            composite_editor_author: TextEdit::new(""),
            composite_editor_tags: TextEdit::new(""),
            composite_editor_show_advanced: false,
            composite_editor_selected_param: None,
            composite_editor_selected_res: None,
            composite_editor_params: Vec::new(),
            composite_editor_resources: Vec::new(),
            layout_designer_open: false,
            layout_designer_effect_type: String::new(),
            layout_designer_blend_id: String::new(),
            layout_designer_id: String::new(),
            layout_designer_name: TextEdit::new(tr("common.customLayout")),
            layout_designer_w: 560.0,
            layout_designer_h: 320.0,
            layout_designer_bg_hex: TextEdit::new("#181B22"),
            layout_designer_bg_grad: TextEdit::new(""),
            layout_designer_bg_image_id: String::new(),
            layout_designer_use_default: false,
            layout_designer_preview: false,
            layout_designer_zoom: 1.0,
            layout_designer_shadow_enabled: false,
            layout_designer_scaling_mode: "fit-width".to_string(),
            layout_designer_controls: Vec::new(),
            layout_designer_overlays: Vec::new(),
            layout_designer_text_labels: Vec::new(),
            layout_designer_selected_kind: "control".to_string(),
            layout_designer_selected_idx: None,
            layout_designer_img_picker_open: false,
            layout_designer_img_target: "background".to_string(),
            layout_designer_img_cat: "all".to_string(),
            layout_designer_saving: false,
            layout_designer_save_error: String::new(),
            layout_designer_label_text_edit: TextEdit::new(""),
            wasm_designer_open: false,
            wasm_designer_node_id: String::new(),
            wasm_designer_name: TextEdit::new(tr("app.customWasmEffect")),
            wasm_designer_category: "utility".to_string(),
            wasm_designer_desc: TextEdit::new(""),
            wasm_designer_tags: TextEdit::new(""),
            midi_add_target_open: false,
            midi_add_target_scope: "global".to_string(),
            midi_add_target_search: TextEdit::new(""),
            setlist_assign_pad: 0,
            resource_picker_for_cab_match: false,
            confirm_modal: None,
            audition: None,
            dragging_library: None,
            dragging_preset: None,
            library_drop_hover: None,
            command_palette_open: false,
            command_palette_query: TextEdit::new(""),
            command_palette_selected: 0,
            command_palette_selected_query: String::new(),
            command_palette_run_selected: false,
            layout_prefs_hydrated: false,
            audio_dropdown_open: None,
            looper_layer_rename_id: None,
            looper_layer_rename_edit: TextEdit::new(""),
            tones_local_tag_filter: String::new(),
            tones_local_new_folder: TextEdit::new(""),
            tones_local_renaming_folder: None,
            tones_local_hover_folder: None,
            tones_local_rename_edit: TextEdit::new(""),
            tones_lib_tag_filter: String::new(),
            tones_lib_extra_filter: LibraryFilter::default(),
            tones_lib_expanded_id: None,
            tones_lib_pack_open: std::collections::HashMap::new(),
            tones_lib_editing_id: None,
            tones_lib_edit_name: TextEdit::new(""),
            tones_lib_edit_tags: TextEdit::new(""),
            tones_lib_edit_category: TextEdit::new(""),
            tones_lib_status_filter: "all".to_string(),
            tones_lib_browse_dir: String::new(),
            tones_lib_saved_filter_name: TextEdit::new(""),
            tones_lib_tag_filters: Vec::new(),
            tones_lib_last_selected_idx: None,
            ts_pack_modal_open: false,
            ts_pack_edit_id: String::new(),
            ts_pack_title: TextEdit::new(""),
            ts_pack_desc: TextEdit::new(""),
            ts_profile_modal_open: false,
            ts_profile_name: TextEdit::new(""),
            ts_profile_bio: TextEdit::new(""),
            ts_publish_pack_id: String::new(),
            t3k_audio_file_path: TextEdit::new(""),
            t3k_audio_start_sec: 0.0,
            t3k_audio_end_sec: 10.0,
            pt_last_click_sec: None,
            pt_editing_loop_idx: None,
            pt_editing_loop_name: TextEdit::new(""),
            pt_pitch_fine: 0.0,
            riff_cap_pattern_type: "click".to_string(),
            riff_cap_click_vol_db: -6.0,
            sg_custom_deg_idx: 0,
            sg_custom_qual_idx: 0,
            tones_t3k_selected_models: HashSet::new(),
            jam_riff_tag_filter: String::new(),
            jam_riff_edit_id: None,
            jam_riff_edit_categories: TextEdit::new(""),
            jam_riff_edit_favorite: false,
            jam_riff_edit_used: false,
            jam_riff_edit_song: TextEdit::new(""),
            jam_riff_edit_preset_id: String::new(),
            jam_riff_export_rate: 0,
            pt_project_sel: String::new(),
            pt_project_name: crate::text_field::TextEdit::new(""),
            pt_project_include_preset: false,
            pt_pending_project: None,
            pt_last_file: String::new(),
            jam_riff_repeat: true,
            setlist_effects_edit_mode: false,
            setlist_dragging_pad: None,
            tuner_ref_editing: false,
            tuner_ref_edit: TextEdit::new("440.0"),
            metronome_bpm_editing: false,
            metronome_bpm_edit: TextEdit::new("120.0"),
            riff_library_path_edit: TextEdit::new(""),
            settings_col_search: TextEdit::new(""),
            settings_col_namz_open: false,
            settings_col_namz_path: TextEdit::new(""),
            last_seen_preset_saved_seq: 0,
            ts_auth_checked_sid: String::new(),
            dynamic_widths: std::collections::HashMap::new(),
            knob_edit_dummy: TextEdit::new(""),
            gate_learn_preset_id: String::new(),
            last_spectrum_watch_key: String::new(),
            multi_rig_save_name: TextEdit::new(tr("app.multiRigMix")),
            blend_new_param_key: "drive".to_string(),
            layout_designer_undo: Vec::new(),
            layout_designer_redo: Vec::new(),
            layout_designer_snap_grid: true,
            layout_designer_base_json: None,
            pending_composite_edit_id: None,
        };
        // Back where the user was, from the state the startup pump brought; done here, before a
        // headless scene sets its own page, so a scene always shows what it names.
        app.sync_ui_view_state();
        app.maybe_check_for_updates();
        app
    }

    /// The engine's levels, for a view that has to be rebuilt when they change. A meter should
    /// bind to `live_levels` instead.
    pub fn levels(&self) -> &crate::model::TelemetryState {
        self.live_levels.note_view_read();
        &self.client.telemetry
    }

    /// The engine's performance and loudness figures, for a view; see [`Self::levels`].
    pub fn dsp_perf(&self) -> &crate::model_ext::DspPerfState {
        self.live_levels.note_view_read();
        &self.client.ext.dsp_perf
    }

    /// Opening the preset list builds only the rows in view, so it shows sooner. A moment later
    /// the rows just past them are built too, so a fling doesn't outrun them. Returns whether
    /// that moment is now.
    fn update_preset_rows_ahead(&mut self, now: Instant) -> bool {
        if self.page != Page::Tones || self.tones_tab != 1 {
            self.preset_list_opened = None;
            self.preset_rows_ahead = false;
            return false;
        }

        let opened = *self.preset_list_opened.get_or_insert(now);

        if self.preset_rows_ahead || now.duration_since(opened) < Duration::from_millis(150) {
            return false;
        }

        self.preset_rows_ahead = true;
        true
    }

    /// Whether to rehearse the next page now, `changed` being what the last poll reported.
    pub fn rehearsal_due(&mut self, changed: bool) -> bool {
        let look = crate::rehearsal::Look(self.client.theme.clone(), self.client.zoom, self.viewport);
        let busy = changed || !self.client.have_state || self.is_heavy_modal_open();
        let due = self.rehearsal.due(look, self.page, busy, Instant::now());

        // Jam can open on the Scale Guide, which is empty until the engine has worked it out. Ask
        // now, so the page is rehearsed, and first shown, as it will be.
        if due {
            self.proto.scale_guide_view_if_changed(&self.client.ext.scale_guide);
        }

        due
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

    /// Portrait `stack` compact layout (`compactMode.ts`): compact AND `width <= height`.
    pub fn is_portrait_stack(&self) -> bool {
        !self.is_wide() && self.viewport[0] <= self.viewport[1]
    }

    /// Short compact height (`compactMode.ts`: `height <= 500`).
    pub fn is_compact_short(&self) -> bool {
        !self.is_wide() && self.viewport[1] <= 500.0
    }

    /// A phone held upright, or a window as narrow: the WebView's `max-width: 600px` in compact.
    pub fn is_narrow(&self) -> bool {
        !self.is_wide() && self.viewport[0] <= 600.0
    }

    /// How wide a dialog of width `w` is in this window: all but a margin of a smaller one.
    pub fn fit_w(&self, w: f32) -> f32 {
        w.min((self.viewport[0] - 16.0).max(1.0)).max(1.0)
    }

    /// Whether the bank name editor is showing: it shows on the bank it was opened for, once that
    /// bank is the current one.
    pub fn setlist_bank_editor_open(&self) -> bool {
        let sl = &self.client.ext.setlists;
        let current = sl
            .banks
            .iter()
            .find(|b| b.id == sl.active_setlist_id)
            .or(sl.banks.first());
        self.setlist_editing_bank
            .as_ref()
            .is_some_and(|id| current.is_some_and(|b| &b.id == id))
    }

    /// How high a dialog of height `h` is in this window: all but a margin of a smaller one.
    pub fn fit_h(&self, h: f32) -> f32 {
        h.min((self.viewport[1] - 16.0).max(1.0)).max(1.0)
    }

    /// The most height a dialog may take; past it the dialog scrolls.
    pub fn dialog_room(&self) -> f32 {
        self.fit_h(f32::INFINITY)
    }

    /// The width of the compact top bar and footer.
    pub fn compact_strip_width(&self) -> f32 {
        self.viewport[0] - self.compact_strip_inset
    }

    /// Compact split view: shows chain over effect editor simultaneously.
    /// Landscape splits when height >= 520; portrait splits when width >= 600 && height >= 800.
    pub fn is_split(&self) -> bool {
        if self.is_wide() {
            true
        } else if self.is_portrait_stack() {
            self.viewport[0] >= 600.0 && self.viewport[1] >= 800.0
        } else {
            self.viewport[1] >= 520.0
        }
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
            || self.ts_pack_modal_open
            || self.ts_profile_modal_open
            || self.jam_riff_capture_open
            || self.blend_editor_open
            || self.composite_editor_open
            || self.layout_designer_open
            || self.wasm_designer_open
            || self.input_levelling_modal_open
            || self.setlist_bank_editor_open()
            || self.looper_layer_rename_id.is_some()
            || self.tones_local_renaming_folder.is_some()
            || self.tones_lib_editing_id.is_some()
            || self.tones_lib_saved_filter_name.focused
            || self.t3k_audio_file_path.focused
            || self.pt_editing_loop_idx.is_some()
            || self.rp_editing_meta_id.is_some()
            || self.ir_drawer_search.focused
            || self.tuner_ref_editing
            || self.metronome_bpm_editing
            || self.bpm_popover_open
            || self.midi_add_target_open
            || self.midi_edit_slot_id.is_some()
            || self.pickup_guitar_name.focused
            || self.multi_rig_save_desc.focused
            || self.multi_rig_save_tags.focused
            || self.preset_details_id.is_some()
            || self.looper_projects_open
            || self.confirm_modal.as_ref().is_some_and(|c| c.prompt.is_some())
            || self.looper_title_edit.focused
            || self.tones_community_search.focused
            || self.tones_local_search.focused
            || self.tones_local_new_folder.focused
            || self.tones_t3k_search.focused
            || self.tones_lib_search.focused
            || self.tones_lib_bulk_tag.focused
            || self.jam_backing_search.focused
            || self.jam_practice_link_title.focused
            || self.jam_practice_link_url.focused
            || self.jam_riff_search.focused
            || self.youtube_api_key_edit.focused
            || self.hosted_plugin_search.focused
            || self.sg_custom_prog_name.focused
            || self.sg_custom_prog_chords.focused
            || self.practice_loop_name.focused
            || self.pt_project_name.focused
            || self.riff_library_path_edit.focused
            || self.settings_col_search.focused
            || self.settings_col_namz_path.focused
            || self.composite_editor_author.focused
            || self.composite_editor_tags.focused
            || self.layout_designer_bg_grad.focused
            || self.layout_designer_label_text_edit.focused
            || self.wasm_designer_tags.focused
            || self.effect_preset_save_name.focused
            || self.layout_picker_keyword.focused
            || self.multi_rig_save_name.focused
    }

    /// Tells the user about models and IRs the active preset needs and the library lacks, once each,
    /// and offers to download the TONE3000 ones again (WebView presets/missingResources.ts). Also
    /// sends the imports whose download links have arrived, and reloads the slots once one lands.
    fn check_missing_resources(&mut self) -> bool {
        let mut changed = false;

        for (m, url) in std::mem::take(&mut self.client.ext.missing_imports_ready) {
            let ext = if m.resource_type == "ir" { ".wav" } else { ".nam" };
            let safe: String = m
                .name
                .chars()
                .map(|c| {
                    if c.is_alphanumeric() || " -_".contains(c) {
                        c
                    } else {
                        '_'
                    }
                })
                .collect();
            self.proto.send("importRemoteResource", serde_json::json!({
                "requestId": format!("missing-{}", m.id),
                "provider": "tone3000",
                "resourceType": m.resource_type,
                "resourceId": m.id,
                "url": url,
                "name": m.name,
                "category": m.category,
                "subfolder": "preset-imports",
                "fileName": format!("{}{ext}", safe.trim()),
                "source": "tone3000",
                "sourceId": m.model_id,
                "metadata": {
                    "provider": "tone3000",
                    "providerKey": if m.provider_key.is_empty() { m.model_id.clone() } else { m.provider_key.clone() },
                    "creatorName": m.creator,
                    "toneId": m.tone_id,
                    "modelId": m.model_id,
                },
            }));
            self.client.ext.missing_importing.insert(m.id.clone());
        }

        if let Some(restore) = self.client.ext.preview_restore_now.take() {
            self.proto.load_preset(&restore);
            changed = true;
        }

        if self.client.ext.missing_reload_pending {
            self.client.ext.missing_reload_pending = false;
            self.proto.reload_preset_resources();
            changed = true;
        }

        if let Some(scene_id) = self.client.ext.preview_play_demo_now.take() {
            if !scene_id.is_empty() && scene_id != self.client.active_scene_id {
                self.proto.select_scene(&mut self.client, &scene_id);
            }

            self.client.demo_playing = true;
            self.proto.play_demo_source(&mut self.client);
            changed = true;
        }

        if let Some(done) = self.client.ext.completed_resource_assign.take() {
            let same_preset = done.preset_id.is_empty() || done.preset_id == self.client.active_preset_id;

            if same_preset {
                if done.for_cab_match {
                    self.client.ext.simple_cab_match_preset_id = self.client.active_preset_id.clone();
                    self.proto.match_simple_cab_to_ir(&done.resource_id);
                    self.resource_picker_for_cab_match = false;
                } else {
                    self.proto.set_node_resource(
                        &mut self.client,
                        &done.node_id,
                        &done.resource_type,
                        &done.resource_id,
                        done.resource_index,
                    );
                    self.request_response_if_needed();
                }
            }

            changed = true;
        }

        if !self.missing_check_due {
            return changed;
        }

        // Before the library arrives every reference looks missing.
        if self.client.resources.values().all(|v| v.is_empty()) || self.confirm_modal.is_some() {
            return changed;
        }

        let Some(raw) = self.client.active_preset.as_ref().and_then(|p| p.raw.as_ref()) else {
            return changed;
        };
        self.missing_check_due = false;
        let missing: Vec<_> = crate::model_ext::find_missing_resources(raw, &self.client.resources)
            .into_iter()
            .filter(|m| {
                !self
                    .client
                    .ext
                    .missing_reported
                    .contains(&format!("{}:{}", m.resource_type, m.id))
            })
            .collect();

        if missing.is_empty() {
            return changed;
        }

        for m in &missing {
            self.client
                .ext
                .missing_reported
                .insert(format!("{}:{}", m.resource_type, m.id));
        }

        let t3k_on = self.client.ext.feature_enabled("tone3000");
        let (fetchable, unfetchable): (Vec<_>, Vec<_>) = missing.into_iter().partition(|m| t3k_on && m.fetchable());

        if !unfetchable.is_empty() {
            let names: Vec<_> = unfetchable.iter().map(|m| m.name.clone()).collect();
            let title = if names.len() == 1 {
                tr("common.aModelIsMissing").to_string()
            } else {
                tr_args("common.modelsAreMissing", &[("count", &names.len())])
            };
            self.client.set_toast(format!("{title}: {}", names.join(", ")));
        }

        if !fetchable.is_empty() {
            let n = fetchable.len();
            let mut list: Vec<String> = fetchable.iter().take(6).map(|m| format!("• {}", m.name)).collect();

            if n > 6 {
                list.push(tr_args("common.andMore", &[("count", &(n - 6))]));
            }

            let msg = tr_args(
                "library.thatAreNoLongerIn",
                &[
                    (
                        "total",
                        &(if n == 1 {
                            tr("library.thisToneUsesATone3000").to_string()
                        } else {
                            tr_args("library.thisToneUsesTone3000Models", &[("count", &n)])
                        }),
                    ),
                    ("names", &list.join("\n")),
                    ("count", &n),
                ],
            );
            self.ask_confirm(
                tr("common.missingTone3000Models"),
                msg,
                tr("common.download"),
                ConfirmAction::DownloadMissingModels(fetchable),
            );
        }

        true
    }

    /// A view's preset filter with the shared source filter applied: Favourites is the view's own,
    /// All/User/Factory come from presets.sourceFilter.
    pub fn effective_preset_filter(&self, view_filter: PresetFilter) -> PresetFilter {
        if view_filter == PresetFilter::Favorites {
            return PresetFilter::Favorites;
        }

        match self.client.preset_source_filter() {
            "user" => PresetFilter::User,
            "factory" => PresetFilter::Factory,
            _ => PresetFilter::All,
        }
    }

    /// Picks a filter chip: Favourites stays with the view, a source choice is saved for every view.
    pub fn choose_preset_filter(&mut self, f: PresetFilter) -> PresetFilter {
        if f == PresetFilter::Favorites {
            return f;
        }

        let v = match f {
            PresetFilter::User => "user",
            PresetFilter::Factory => "factory",
            _ => "all",
        };

        self.proto.set_app_setting(
            &mut self.client,
            app_config::PRESETS_SOURCE_FILTER,
            serde_json::json!(v),
        );
        PresetFilter::All
    }

    pub fn ask_confirm(
        &mut self,
        title: impl Into<String>,
        message: impl Into<String>,
        confirm_label: impl Into<String>,
        action: ConfirmAction,
    ) {
        let danger = action.is_destructive();
        self.confirm_modal = Some(ConfirmModalState {
            title: title.into(),
            message: message.into(),
            confirm_label: confirm_label.into(),
            action,
            danger,
            alert_only: false,
            prompt: None,
        });
    }

    pub fn ask_alert(&mut self, title: impl Into<String>, message: impl Into<String>) {
        self.confirm_modal = Some(ConfirmModalState {
            title: title.into(),
            message: message.into(),
            confirm_label: tr("common.ok").to_string(),
            action: ConfirmAction::Noop,
            danger: false,
            alert_only: true,
            prompt: None,
        });
    }

    pub fn ask_prompt(
        &mut self,
        title: impl Into<String>,
        message: impl Into<String>,
        placeholder: impl Into<String>,
        initial: &str,
        confirm_label: impl Into<String>,
        action: ConfirmAction,
    ) {
        self.confirm_modal = Some(ConfirmModalState {
            title: title.into(),
            message: message.into(),
            confirm_label: confirm_label.into(),
            action,
            danger: false,
            alert_only: false,
            prompt: Some((placeholder.into(), TextEdit::new(initial))),
        });
        self.pending_focus_key = Some("confirm/prompt-input".to_string());
    }

    /// "Remove unused…": confirms, then asks the engine to remove the models and IRs the app
    /// stores. Like the WebView, only entries the engine marks `inAppData` are offered; the engine
    /// itself keeps anything a preset or blend uses and answers `resourceCleanupResult`.
    pub fn ask_cleanup_unused_resources(&mut self) {
        let mut items: Vec<(String, String)> = Vec::new();
        let mut bytes: u64 = 0;

        for rtype in ["nam", "ir"] {
            if let Some(list) = self.client.resources.get(rtype) {
                for r in list.iter().filter(|r| r.in_app_data == Some(true)) {
                    items.push((rtype.to_string(), r.id.clone()));
                    bytes += r.size_bytes;
                }
            }
        }

        if items.is_empty() {
            self.client.set_toast(tr("app.nothingToRemoveTheApp"));
            return;
        }

        let size = if bytes > 0 {
            tr_args(
                "app.upToMb",
                &[("bytes", &format!("{:.1}", bytes as f64 / (1024.0 * 1024.0)))],
            )
        } else {
            String::new()
        };
        self.ask_confirm(
            tr("app.removeUnusedModelsAndIrs"),
            tr_args("app.removeTheModelsAndIrs", &[("size", &size)]),
            tr("common.remove"),
            ConfirmAction::CleanupUnusedResources(items),
        );
    }

    pub fn saved_library_filters(&self) -> Vec<SavedFilter> {
        saved_filters::parse(self.client.ext.app_settings.get(app_config::RESOURCES_SAVED_FILTERS))
    }

    /// The library's filters as they are set now, as a saved filter keeps them.
    pub fn library_filter(&self) -> LibraryFilter {
        let first_tag = Some(self.tones_lib_tag_filter.trim().to_string()).filter(|t| !t.is_empty());
        LibraryFilter {
            query: self.tones_lib_search.text.trim().to_string(),
            kind: self.tones_lib_kind.clone(),
            architecture: if self.tones_lib_arch == "any" {
                "all".to_string()
            } else {
                self.tones_lib_arch.clone()
            },
            sort: if self.tones_lib_sort == "modified" {
                "recent".to_string()
            } else {
                self.tones_lib_sort.clone()
            },
            favorites_only: self.tones_lib_source == "favorites",
            tags: first_tag
                .into_iter()
                .chain(self.tones_lib_extra_filter.tags.iter().cloned())
                .collect(),
            ..self.tones_lib_extra_filter.clone()
        }
    }

    /// Shows the library through a saved filter, in place of the filters set now.
    pub fn apply_library_filter(&mut self, filter: &LibraryFilter) {
        let one_of = |value: &str, allowed: &[&str], fallback: &str| {
            if allowed.contains(&value) {
                value.to_string()
            } else {
                fallback.to_string()
            }
        };
        self.tones_lib_source = if filter.favorites_only { "favorites" } else { "library" }.to_string();
        self.tones_lib_search = TextEdit::new(&filter.query);
        self.tones_lib_kind = one_of(&filter.kind, &["nam", "ir"], "all");
        self.tones_lib_arch = one_of(&filter.architecture, &["A1", "A2"], "any");
        self.tones_lib_sort = if filter.sort == "recent" {
            "modified".to_string()
        } else {
            one_of(&filter.sort, &["size"], "name")
        };
        self.tones_lib_tag_filter = filter.tags.first().cloned().unwrap_or_default();
        self.tones_lib_extra_filter = filter.without_toolbar_fields();
        self.tones_lib_places_open = false;
        self.tones_lib_page = 0;
    }

    pub fn execute_confirm_action(&mut self, action: ConfirmAction) {
        match action {
            ConfirmAction::DeletePreset(id) => {
                let deleting_active = self.client.active_preset_id == id;
                self.proto.delete_preset(&id);
                self.client.preset_list.retain(|p| p.id != id);

                if self.preset_details_id.as_deref() == Some(id.as_str()) {
                    self.preset_details_id = None;
                }

                // Engine keeps playing a deleted preset until another is loaded; switch to the
                // next preset so the user is never left editing a deleted ghost preset.
                if deleting_active {
                    if let Some(next) = self.client.preset_list.first().map(|p| p.id.clone()) {
                        self.proto.load_preset(&next);
                    }
                }
            }
            ConfirmAction::DeleteScene(id) => {
                self.proto.remove_scene(&id);
            }
            ConfirmAction::DeleteRiff(id) => {
                self.proto.delete_riff(&id);
            }
            ConfirmAction::DeletePracticeProject(id) => {
                self.delete_practice_project(&id);
            }
            ConfirmAction::DeletePracticeLoop(i) => {
                if i < self.client.ext.practice.saved_loops.len() {
                    self.client.ext.practice.saved_loops.remove(i);

                    match self.client.ext.practice.active_loop_idx {
                        Some(active) if active == i => {
                            self.client.ext.practice.active_loop_idx = None;
                            self.client.ext.practice.looping = false;
                            self.proto
                                .practice_cmd("setPracticeToolLooping", serde_json::json!({ "enabled": false }));
                            self.proto
                                .practice_cmd("setPracticeToolLoopRegion", serde_json::json!({}));
                        }
                        Some(active) if active > i => {
                            self.client.ext.practice.active_loop_idx = Some(active - 1);
                        }
                        _ => {}
                    }

                    self.proto.save_practice_loops(&mut self.client);
                }
            }
            ConfirmAction::DeletePracticeLink(link_id) => {
                self.remove_practice_project_link(&link_id);
            }
            ConfirmAction::OverwritePracticeProject => {
                self.save_practice_project();
            }
            ConfirmAction::BrowsePracticeFile => {
                self.proto.practice_cmd("browsePracticeToolFile", serde_json::json!({}));
            }
            ConfirmAction::DeleteFolder(id) => {
                self.proto.delete_preset_folder(&id);

                if self.tones_local_folder == id {
                    self.tones_local_folder.clear();
                }
            }
            ConfirmAction::RemoveLibraryFolder(path) => {
                self.client
                    .ext
                    .folder_roots
                    .retain(|r| !r.path.eq_ignore_ascii_case(&path));
                self.client.ext.watch_folders.retain(|p| !p.eq_ignore_ascii_case(&path));

                if self.tones_lib_source == format!("folder:{path}") {
                    self.tones_lib_source = "all".to_string();
                }

                self.proto.persist_folder_roots(&mut self.client);
                self.proto.send("reindexLocalFolders", serde_json::json!({}));
                self.client.ext.local_index.last_query_sig.clear();
            }
            ConfirmAction::DeleteSavedFilter(name) => {
                let mut filters = self.saved_library_filters();
                filters.retain(|f| f.name != name);
                self.proto.set_app_setting(
                    &mut self.client,
                    app_config::RESOURCES_SAVED_FILTERS,
                    saved_filters::to_setting(&filters),
                );
            }
            ConfirmAction::DeleteLibraryResource(rtype, id) => {
                self.proto.delete_library_resource(&rtype, &id);
                // Selection keys are `lib:<id>` for library rows (see the Models & IRs rows).
                self.tones_lib_selected.remove(&format!("lib:{id}"));
                self.tones_lib_selected.remove(&id);
            }
            ConfirmAction::DeleteLibraryResources(items) => {
                for (rtype, id) in &items {
                    self.proto.delete_library_resource(rtype, id);
                }

                self.tones_lib_selected.clear();
            }
            ConfirmAction::CleanupUnusedResources(items) => {
                self.proto.cleanup_resource_library(&items);
                self.client.set_toast(tr("app.removingUnusedModelsAndIrs"));
            }
            ConfirmAction::DeleteSetlistBank(id) => {
                self.proto.delete_setlist(&id);
            }
            ConfirmAction::ClearSetlistPad(sl_id, slot_idx) => {
                self.proto.set_setlist_slot(&sl_id, slot_idx, "");
            }
            ConfirmAction::OverwriteSetlistPad(sl_id, slot_idx, preset_id, preset_name) => {
                self.proto.set_setlist_slot(&sl_id, slot_idx, &preset_id);

                if let Some(bank) = self.client.ext.setlists.banks.iter_mut().find(|b| b.id == sl_id) {
                    if bank.slots.len() <= slot_idx {
                        bank.slots.resize(slot_idx + 1, String::new());
                    }

                    bank.slots[slot_idx] = preset_id;
                }

                self.client.set_toast(tr_args(
                    "common.onPad",
                    &[("presetName", &preset_name), ("slotIdx", &(slot_idx + 1))],
                ));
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
            ConfirmAction::UninstallCommunityPack(id, title) => {
                self.proto
                    .send("deleteInstalledPresetArchive", serde_json::json!({ "id": id }));
                let archive = self
                    .client
                    .ext
                    .app_settings
                    .get(crate::app_config::TONE_SHARING_INSTALLED_PACKS)
                    .and_then(|v| v.as_array())
                    .and_then(|a| {
                        a.iter()
                            .find(|e| e.get("id").and_then(|x| x.as_str()) == Some(id.as_str()))
                    })
                    .and_then(|e| e.get("archivePath").and_then(|x| x.as_str()))
                    .unwrap_or("")
                    .to_string();
                self.proto.delete_imported_tone_sharing_pack(&archive);
                self.client
                    .set_toast(tr_args("tones.uninstalling", &[("titleUn", &title)]));
            }
            ConfirmAction::DeleteBlend(id) => {
                self.proto.delete_blend_definition(&id);
                self.client.ext.blends.retain(|b| b.id != id);
            }
            ConfirmAction::DeleteComposite(id) => {
                self.proto.delete_composite_definition(&id);
            }
            ConfirmAction::DeleteLayout(et, lid, bid) => {
                let mut payload = serde_json::json!({ "effectType": et, "layoutId": lid });

                if !bid.is_empty() {
                    payload["blendId"] = serde_json::json!(bid);
                }

                self.proto.send("deleteLayout", payload);
            }
            ConfirmAction::DeleteCustomEffect(id) => {
                self.proto.delete_custom_effect_entry(&id);
            }
            ConfirmAction::DeleteEffectPreset(et, pid) => {
                self.proto.delete_effect_preset(&et, &pid);
            }
            ConfirmAction::OverwriteEffectPreset(et, name, nid) => {
                self.proto.save_effect_preset(&et, &name, &nid);
                self.effect_preset_save_name = TextEdit::new("");
            }
            ConfirmAction::DeleteInputLevellingProfile(id) => {
                self.proto
                    .send("deleteInputLevellingProfile", serde_json::json!({ "id": id }));
            }
            ConfirmAction::DownloadMissingModels(models) => {
                let mut tones: Vec<String> = Vec::new();

                for m in models {
                    if !tones.contains(&m.tone_id) {
                        tones.push(m.tone_id.clone());
                    }

                    self.client.ext.missing_downloads.push(m);
                }

                for t in &tones {
                    self.client.ext.missing_replies.remove(t);
                    self.proto.fetch_tone3000_models(t);
                }

                self.client.set_toast(tr("app.downloadingMissingModels"));
            }
            ConfirmAction::DeleteMultiRigPreset(id) => {
                self.proto
                    .send("removeCompositePreset", serde_json::json!({ "id": id }));
            }
            ConfirmAction::DeleteScaleProgression(del_id) => {
                self.proto
                    .scale_guide_progression_action(serde_json::json!({ "action": "delete", "id": del_id }));
                self.client
                    .ext
                    .scale_guide
                    .user_progressions
                    .retain(|(id, _, _)| id != &del_id);
                self.client.ext.scale_guide.progression.clear();
                self.client.ext.scale_guide.progression_step = 0;
                self.client.ext.scale_guide.progression_anchor_step = 0;
                self.proto.scale_guide_view(&self.client.ext.scale_guide);
                self.proto.save_scale_guide_settings(&mut self.client);
            }
            ConfirmAction::DeleteMidiSlot(slot_id) => {
                self.proto
                    .send("removeAutomationSlot", serde_json::json!({ "slotId": slot_id }));
            }
            ConfirmAction::DeleteLooperLayer(layer_id) => {
                self.proto.remove_looper_layer(&layer_id);
            }
            ConfirmAction::DiscardBlendEditor => {
                self.blend_editor_open = false;
            }
            ConfirmAction::DiscardCompositeEditor => {
                self.composite_editor_open = false;
            }
            ConfirmAction::DiscardLayoutDesigner => {
                self.layout_designer_saving = false;
                self.layout_designer_open = false;
            }
            ConfirmAction::ResetLayoutDesigner => {
                crate::ui::designers::reset_layout_designer_in_place(self);
            }
            ConfirmAction::DiscardRiffEdit => {
                if self.client.ext.riffs.capture.active || self.client.ext.riffs.capture.armed {
                    self.proto
                        .send("stopRiffCapture", serde_json::json!({ "canceled": true }));
                }

                self.proto.send("stopDemoAudio", serde_json::json!({}));
                self.jam_riff_capture_open = false;
                self.jam_riff_edit_id = None;
            }
            ConfirmAction::Noop | ConfirmAction::RenamePresetFolder(_) => {}
        }
    }

    pub fn execute_confirm_action_with_text(&mut self, action: ConfirmAction, input: &str) {
        match action {
            ConfirmAction::RenamePresetFolder(folder_id) => {
                let name = input.trim();

                if !name.is_empty() {
                    self.proto.rename_preset_folder(&folder_id, name);
                }
            }
            other => self.execute_confirm_action(other),
        }
    }

    pub fn toggle_tuner(&mut self) {
        let open = !self.tuner_modal_open;
        self.close_all_popovers();
        self.tuner_modal_open = open;

        if open {
            let rf = self.client.ext.tuner.reference_hz;
            let lm = self.client.ext.tuner.live_mode;
            self.proto
                .tuner_action("start", serde_json::json!({ "referenceFrequency": rf }));
            self.proto
                .tuner_action("setLiveMode", serde_json::json!({ "liveMode": lm }));
        }
    }

    pub fn toggle_settings(&mut self) {
        self.close_all_popovers();

        if self.page == Page::Settings {
            self.page = self.page_before_settings;
        } else {
            self.page_before_settings = self.page;
            self.page = Page::Settings;
        }
    }

    pub fn close_all_popovers(&mut self) {
        let was_midi = self.midi_modal_open;
        let was_tuner = self.tuner_modal_open;
        let was_out_status = self.output_status_flyout_open;
        let was_riff_modal = self.jam_riff_capture_open;
        let was_il_modal = self.input_levelling_modal_open;
        self.preset_chooser_open = false;
        self.client.loading_preset_id.clear();
        self.new_preset_menu_open = false;
        self.preset_extra_menu_open = false;
        self.save_preset_modal_open = false;
        self.after_save_action = None;
        self.save_preset_folder_open = false;
        self.looper_projects_open = false;
        self.looper_options_open = false;
        self.layout_picker_open = false;
        self.editing_knob = None;
        self.confirm_modal = None;
        self.command_palette_open = false;
        self.audio_dropdown_open = None;
        self.dropdown = None;
        self.sg_setup_open = false;
        self.sg_custom_prog_open = false;
        self.settings_col_namz_open = false;
        self.layout_designer_img_picker_open = false;
        self.tuner_ref_editing = false;
        self.metronome_bpm_editing = false;
        self.preset_details_id = None;
        self.theme_flyout_open = false;
        self.controls_sheet_open = false;
        self.options_sheet_open = false;
        self.global_eq_open = false;
        self.input_levelling_flyout_open = false;
        self.input_levelling_modal_open = false;

        if was_il_modal {
            self.after_input_levelling_modal_closed();
        }

        self.input_mode_flyout_open = false;
        self.gate_settings_flyout_open = false;
        self.output_status_flyout_open = false;

        if was_out_status {
            self.after_output_status_closed();
        }

        self.bpm_popover_open = false;
        self.demo_clip_menu_open = false;
        self.tuner_modal_open = false;
        self.metronome_modal_open = false;
        self.midi_modal_open = false;

        if was_midi {
            self.after_midi_modal_closed();
        }

        if was_tuner {
            self.after_tuner_modal_closed();
        }

        self.jam_riff_capture_open = false;

        if was_riff_modal {
            self.after_riff_capture_closed();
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
        self.ts_pack_modal_open = false;
        self.ts_profile_modal_open = false;
        self.practice_eq_modal_open = false;
        self.blend_editor_open = false;
        self.composite_editor_open = false;
        self.layout_designer_open = false;
        self.wasm_designer_open = false;
        self.midi_add_target_open = false;
        self.client.ext.community_pack_detail = None;
        self.client.ext.community_item_detail = None;
        self.client.ext.community_item_detail_data = crate::model_ext::CommunityItemDetailData::default();
    }

    fn after_input_levelling_modal_closed(&mut self) {
        self.proto.send("stopInputLevellingTraining", serde_json::json!({}));
    }

    fn after_output_status_closed(&mut self) {
        self.proto.stop_loudness_watch(1);
    }

    fn after_midi_modal_closed(&mut self) {
        self.proto
            .send("setMidiLogEnabled", serde_json::json!({ "enabled": false }));
        self.proto.send("cancelMidiLearn", serde_json::json!({}));
        self.proto.send("armKeyLearn", serde_json::json!({ "slotId": "" }));
        self.client.ext.automation.midi_learn_slot_id.clear();
        self.client.ext.automation.key_learn_slot_id.clear();
    }

    fn after_tuner_modal_closed(&mut self) {
        self.client.ext.tuner.intonation.reset_readings();
        self.client.ext.tuner_cent_history.clear();
        self.proto.tuner_action("stop", serde_json::json!({}));
    }

    fn after_riff_capture_closed(&mut self) {
        if self.client.ext.riffs.capture.active || self.client.ext.riffs.capture.armed {
            self.proto.stop_riff_capture();
        }

        if !self.client.ext.riffs.playing_take_id.is_empty() || self.client.demo_playing {
            self.proto.send("stopDemoAudio", serde_json::json!({}));
            self.client.ext.riffs.playing_take_id.clear();
        }

        self.jam_riff_edit_id = None;
    }

    /// Closes the topmost open popover, menu or modal, as Escape does: the last that `ui::shell`
    /// draws, so a menu opened from a modal closes and leaves the modal. False when none is open.
    pub fn close_top_layer(&mut self) -> bool {
        macro_rules! close {
            ($open:expr, $shut:expr) => {
                if $open {
                    $shut;
                    return true;
                }
            };
        }
        close!(self.audio_dropdown_open.is_some(), self.audio_dropdown_open = None);
        close!(self.dropdown.is_some(), self.dropdown = None);
        close!(self.sg_setup_open, self.sg_setup_open = false);
        close!(self.sg_custom_prog_open, self.sg_custom_prog_open = false);
        close!(self.settings_col_namz_open, self.settings_col_namz_open = false);
        close!(self.confirm_modal.is_some(), self.confirm_modal = None);
        close!(self.midi_add_target_open, self.midi_add_target_open = false);
        close!(self.save_preset_folder_open, self.save_preset_folder_open = false);
        close!(
            self.layout_designer_img_picker_open,
            self.layout_designer_img_picker_open = false
        );
        close!(self.looper_projects_open, self.looper_projects_open = false);
        close!(self.looper_options_open, self.looper_options_open = false);
        close!(self.command_palette_open, self.command_palette_open = false);
        close!(self.pending_preset_action.is_some(), self.pending_preset_action = None);
        close!(
            self.client.ext.other_input_hint.suggested_mode.is_some(),
            self.dismiss_other_input_hint()
        );
        close!(self.wasm_designer_open, self.wasm_designer_open = false);
        close!(
            self.layout_designer_open,
            crate::ui::designers::request_close_layout_designer(self)
        );
        close!(
            self.composite_editor_open,
            crate::ui::designers::request_close_composite_editor(self)
        );
        close!(
            self.blend_editor_open,
            crate::ui::designers::request_close_blend_editor(self)
        );
        close!(self.practice_eq_modal_open, self.practice_eq_modal_open = false);
        close!(self.client.ext.community_item_detail.is_some(), {
            self.client.ext.community_item_detail = None;
            self.client.ext.community_item_detail_data = crate::model_ext::CommunityItemDetailData::default();
        });
        close!(
            self.client.ext.community_pack_detail.is_some(),
            self.client.ext.community_pack_detail = None
        );
        close!(self.ts_profile_modal_open, self.ts_profile_modal_open = false);
        close!(self.ts_pack_modal_open, self.ts_pack_modal_open = false);
        close!(self.ts_publish_modal_open, self.ts_publish_modal_open = false);
        close!(self.ts_auth_modal_open, self.ts_auth_modal_open = false);
        close!(self.update_modal_open, self.update_modal_open = false);
        close!(self.layout_picker_open, self.layout_picker_open = false);
        close!(self.midi_learn_menu.is_some(), self.midi_learn_menu = None);
        close!(self.context_menu.is_some(), self.context_menu = None);
        close!(self.enum_menu.is_some(), self.enum_menu = None);
        close!(self.effect_presets_menu_open, self.effect_presets_menu_open = false);
        close!(self.resource_picker.is_some(), {
            self.resource_picker = None;
            self.resource_picker_for_cab_match = false;
        });
        close!(self.effect_picker.is_some(), self.effect_picker = None);
        close!(self.jam_riff_capture_open, {
            self.jam_riff_capture_open = false;
            self.after_riff_capture_closed();
        });
        close!(self.midi_modal_open, {
            self.midi_modal_open = false;
            self.midi_add_target_open = false;
            self.after_midi_modal_closed();
        });
        close!(self.metronome_modal_open, {
            self.metronome_modal_open = false;
            self.metronome_bpm_editing = false;
        });
        close!(self.tuner_modal_open, {
            self.tuner_modal_open = false;
            self.tuner_ref_editing = false;
            self.after_tuner_modal_closed();
        });
        close!(self.global_eq_open, self.global_eq_open = false);
        close!(self.options_sheet_open, self.options_sheet_open = false);
        close!(self.controls_sheet_open, self.controls_sheet_open = false);
        close!(self.theme_flyout_open, self.theme_flyout_open = false);
        close!(self.demo_clip_menu_open, self.demo_clip_menu_open = false);
        close!(self.bpm_popover_open, self.bpm_popover_open = false);
        close!(self.output_status_flyout_open, {
            self.output_status_flyout_open = false;
            self.after_output_status_closed();
        });
        close!(self.gate_settings_flyout_open, self.gate_settings_flyout_open = false);
        close!(self.input_levelling_modal_open, {
            self.input_levelling_modal_open = false;
            self.after_input_levelling_modal_closed();
        });
        close!(
            self.input_levelling_flyout_open,
            self.input_levelling_flyout_open = false
        );
        close!(self.input_mode_flyout_open, self.input_mode_flyout_open = false);
        close!(self.preset_details_id.is_some(), self.preset_details_id = None);
        close!(self.save_preset_modal_open, {
            self.save_preset_modal_open = false;
            self.after_save_action = None;
            self.save_preset_folder_open = false;
        });
        close!(self.preset_extra_menu_open, self.preset_extra_menu_open = false);
        close!(self.new_preset_menu_open, self.new_preset_menu_open = false);
        close!(self.preset_chooser_open, {
            self.preset_chooser_open = false;
            self.client.loading_preset_id.clear();
        });
        false
    }

    pub fn open_preset_details(&mut self, preset_id: &str) {
        self.preset_details_id = Some(preset_id.to_string());
        self.preset_details_scene_idx = 0;

        if let Some(active) = self.client.active_preset.as_ref().filter(|p| p.id == preset_id) {
            if let Some(idx) = active.scenes.iter().position(|sc| sc.id == self.client.active_scene_id) {
                self.preset_details_scene_idx = idx;
            }

            self.client.ext.inspected_preset = Some(active.clone());
        } else {
            self.client.ext.inspected_preset = None;
            self.client.ext.inspected_preset_errors.remove(preset_id);
            self.proto.get_preset_by_id(preset_id);
        }
    }

    pub fn open_community_item_detail(&mut self, item: crate::model_ext::CommunityItem) {
        let iid = item.id.clone();
        self.community_detail_scene_idx = 0;
        self.preset_details_chain_scroll_x = 0.0;
        self.preset_details_chain_drag_origin = None;
        self.client.ext.community_item_detail = Some(item);
        self.client.ext.community_item_detail_data = crate::model_ext::CommunityItemDetailData {
            item_id: iid.clone(),
            loading: true,
            ..Default::default()
        };
        self.proto
            .tone_sharing_action(serde_json::json!({ "action": "fetchItemDetail", "itemId": iid }));
    }

    pub fn stop_community_preview(&mut self) {
        if self.client.demo_playing {
            self.client.demo_playing = false;
            self.proto.send("stopDemoAudio", serde_json::json!({}));
        }

        let ext = &mut self.client.ext;
        let pending = std::mem::take(&mut ext.previewing_community_item_id);
        let loaded = ext
            .previewing_community_confirmed
            .take()
            .is_some_and(|(id, _)| id == pending);
        ext.previewing_community_title.clear();
        ext.preview_play_demo_pending = None;
        ext.preview_play_demo_now = None;
        let restore = std::mem::take(&mut ext.prior_preset_before_preview);
        // A preview still downloading may load after this: `preview_cancelled` undoes it then.
        ext.preview_cancelled =
            (!pending.is_empty() && !loaded && !restore.is_empty()).then(|| (pending, restore.clone()));

        if !restore.is_empty() {
            self.proto.load_preset(&restore);
        }
    }

    /// Loads community item `item_id` for preview, keeping the preset to go back to when none is
    /// being previewed yet. Prompts to save/discard first if the active preset has unsaved edits.
    pub fn start_community_preview(&mut self, item_id: &str, title: &str) {
        if self.client.ext.prior_preset_before_preview.is_empty()
            && self.client.active_preset_dirty
            && self.client.active_preset.is_some()
        {
            self.request_preset_action(PendingPresetAction::PreviewCommunityItem(
                item_id.to_string(),
                title.to_string(),
            ));
            return;
        }

        self.start_community_preview_unchecked(item_id, title);
    }

    fn start_community_preview_unchecked(&mut self, item_id: &str, title: &str) {
        let ext = &mut self.client.ext;

        if ext.prior_preset_before_preview.is_empty() {
            ext.prior_preset_before_preview = self.client.active_preset_id.clone();
        }

        ext.previewing_community_item_id = item_id.to_string();
        ext.previewing_community_title = title.to_string();
        self.proto.send(
            "previewCommunityItem",
            serde_json::json!({ "itemId": item_id, "title": title }),
        );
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
        let valid = self.client.active_preset.as_ref().is_some_and(|p| {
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
                // A hash, not text: this runs for every message of levels.
                use std::hash::{DefaultHasher, Hash, Hasher};
                let mut h = DefaultHasher::new();
                (&n.id, &n.node_type).hash(&mut h);

                for (k, v) in &n.params {
                    // To a thousandth: smaller changes don't show in the curve.
                    (k, (*v * 1000.0).round() as i64).hash(&mut h);
                }

                for i in 0..2 {
                    n.resource_at(i).map(|r| (&r.resource_id, &r.file_path)).hash(&mut h);
                }

                h.finish()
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
                            self.client.ext.ir_alignment = crate::model_ext::IrAlignmentData::default();
                            self.proto.analyze_ir_alignment(ir_a, ir_b);
                        }

                        let off = node.param("slotBOffset", 0.0);
                        self.proto
                            .request_ir_alignment_response(ir_a, ir_b, off, serde_json::json!(node.params));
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
            || self.tuner_modal_open
            || self.global_eq_open
            || self.midi_modal_open
            || self.metronome_modal_open
            || self.layout_picker_open
            || self.pending_preset_action.is_some()
            || self.update_modal_open
            || self.ts_auth_modal_open
            || self.ts_publish_modal_open
            || self.ts_pack_modal_open
            || self.ts_profile_modal_open
            || self.jam_riff_capture_open
            || self.input_levelling_modal_open
            || self.controls_sheet_open
            || self.options_sheet_open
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
                if id != self.client.active_preset_id {
                    self.client.loading_preset_id = id.clone();
                }

                self.proto.load_preset(&id);
                self.preset_details_id = None;
            }
            PendingPresetAction::LoadPresetWithScene(id, scene_id) => {
                if id != self.client.active_preset_id {
                    self.client.loading_preset_id = id.clone();
                }

                self.proto.load_preset_with_scene(&id, &scene_id);
                self.preset_details_id = None;
            }
            PendingPresetAction::PreviewCommunityItem(item_id, title) => {
                self.start_community_preview_unchecked(&item_id, &title);
            }
            PendingPresetAction::StepPreset(delta) => {
                self.proto.step_preset(&self.client, delta as isize);
            }
            PendingPresetAction::RandomPreset => {
                let fld = self.preset_chooser_folder.clone();
                self.proto.load_random_preset(&self.client, &fld);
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
            }
            PendingPresetAction::SelectSetlistCursor(idx) => {
                self.proto.set_setlist_cursor(idx);
            }
        }
    }

    pub fn handle_dropped_file(&mut self, path: &str) {
        let lower = path.to_lowercase();
        let file_name = std::path::Path::new(path)
            .file_name()
            .map(|f| f.to_string_lossy().into_owned())
            .unwrap_or_default();

        if lower.ends_with(".soundshed.preset")
            || lower.ends_with(".soundshed.presets")
            || lower.ends_with(".presets")
            || lower.ends_with(".zip")
        {
            self.proto
                .send("importPresetArchiveFile", serde_json::json!({ "path": path }));
            self.client.set_toast(tr("app.importingPresetArchive"));
        } else if lower.ends_with(".namz") {
            self.import_blend_archive_path(path);
        } else if lower.ends_with(".gp")
            || lower.ends_with(".gp3")
            || lower.ends_with(".gp4")
            || lower.ends_with(".gp5")
            || lower.ends_with(".gp7")
            || lower.ends_with(".gpx")
            || lower.ends_with(".musicxml")
            || lower.ends_with(".mxl")
            || lower.ends_with(".xml")
            || lower.ends_with(".capx")
            || lower.ends_with(".atex")
            || lower.ends_with(".alphatex")
        {
            // The engine stores a tab from its bytes (importPracticeToolTabData), as Nano Q and
            // the WebView send a dropped score; requestPracticeToolTab only reopens a stored id.
            match std::fs::read(path) {
                Ok(bytes) if bytes.len() <= 16 * 1024 * 1024 => {
                    self.page = Page::Jam;
                    self.jam_section = 4;
                    self.jam_practice_tab = 1;
                    self.proto.send(
                        "importPracticeToolTabData",
                        serde_json::json!({
                            "fileName": file_name,
                            "data": crate::protocol_ext::encode_base64(&bytes)
                        }),
                    );
                    self.client.set_toast(tr("app.loadingTablature"));
                }
                Ok(_) => self.client.set_toast(tr("app.theFileIsLargerThan")),
                Err(e) => self
                    .client
                    .set_toast(tr_args("app.theFileCouldNotBe", &[("value", &e)])),
            }
        } else if lower.ends_with(".nam") {
            let target_nid = self.client.active_preset.as_ref().and_then(|p| {
                p.graph
                    .find_node(&self.selected_node_id)
                    .filter(|n| {
                        self.client
                            .find_effect_type(&n.node_type)
                            .is_some_and(|e| e.resource_type == "nam")
                    })
                    .or_else(|| {
                        p.graph.nodes.iter().find(|n| {
                            self.client
                                .find_effect_type(&n.node_type)
                                .is_some_and(|e| e.resource_type == "nam")
                        })
                    })
                    .map(|n| n.id.clone())
            });

            if let Some(nid) = target_nid {
                self.proto
                    .set_node_resource_with_path(&mut self.client, &nid, "nam", "", path, 0);
                self.client.set_toast(tr("app.loadedDroppedNamModel"));
            } else {
                self.proto.save_local_library_resource(path, "nam", "", false);
                self.client.set_toast(tr("app.importedNamModelIntoLibrary"));
            }
        } else if lower.ends_with(".ir") {
            let target_nid = self.client.active_preset.as_ref().and_then(|p| {
                p.graph
                    .find_node(&self.selected_node_id)
                    .filter(|n| {
                        self.client
                            .find_effect_type(&n.node_type)
                            .is_some_and(|e| e.resource_type == "ir")
                    })
                    .or_else(|| {
                        p.graph.nodes.iter().find(|n| {
                            self.client
                                .find_effect_type(&n.node_type)
                                .is_some_and(|e| e.resource_type == "ir")
                        })
                    })
                    .map(|n| n.id.clone())
            });

            if let Some(nid) = target_nid {
                self.proto
                    .set_node_resource_with_path(&mut self.client, &nid, "ir", "", path, 0);
                self.client.set_toast(tr("app.loadedDroppedIr"));
            } else {
                self.proto.save_local_library_resource(path, "ir", "", false);
                self.client.set_toast(tr("app.importedIrIntoLibrary"));
            }
        } else if lower.ends_with(".wav")
            || lower.ends_with(".aif")
            || lower.ends_with(".aiff")
            || lower.ends_with(".mp3")
            || lower.ends_with(".flac")
            || lower.ends_with(".ogg")
            || lower.ends_with(".m4a")
        {
            if self.page == Page::Jam && self.jam_section == 4 {
                self.proto
                    .send("loadPracticeToolFile", serde_json::json!({ "path": path }));
                self.client.set_toast(tr("app.loadingAudioIntoPracticeTool"));
            } else if self.page == Page::Jam && self.jam_section == 3 {
                self.import_dropped_riff_audio(path, &file_name);
            } else if lower.ends_with(".wav")
                || lower.ends_with(".aif")
                || lower.ends_with(".aiff")
                || lower.ends_with(".flac")
            {
                let target_nid = self.client.active_preset.as_ref().and_then(|p| {
                    p.graph
                        .find_node(&self.selected_node_id)
                        .filter(|n| {
                            self.client
                                .find_effect_type(&n.node_type)
                                .is_some_and(|e| e.resource_type == "ir")
                        })
                        .or_else(|| {
                            p.graph.nodes.iter().find(|n| {
                                self.client
                                    .find_effect_type(&n.node_type)
                                    .is_some_and(|e| e.resource_type == "ir")
                            })
                        })
                        .map(|n| n.id.clone())
                });

                if let Some(nid) = target_nid {
                    self.proto
                        .set_node_resource_with_path(&mut self.client, &nid, "ir", "", path, 0);
                    self.client.set_toast(tr("app.loadedDroppedIr"));
                } else if self.page == Page::Tones && self.tones_tab == 3 {
                    self.proto.save_local_library_resource(path, "ir", "", false);
                    self.client.set_toast(tr("app.importedIrIntoLibrary"));
                } else {
                    self.import_dropped_riff_audio(path, &file_name);
                }
            } else {
                // Global audio drop (.mp3/.ogg/.m4a) outside Practice/Riff -> import as riff audio
                self.import_dropped_riff_audio(path, &file_name);
            }
        } else {
            let ext = std::path::Path::new(path)
                .extension()
                .map(|e| format!(".{}", e.to_string_lossy()))
                .unwrap_or_else(|| file_name.clone());
            self.client
                .set_toast(tr_args("app.unsupportedFileType", &[("value", &ext)]));
        }
    }

    fn import_dropped_riff_audio(&mut self, path: &str, file_name: &str) {
        const MAX_DROP_AUDIO_BYTES: u64 = 50 * 1024 * 1024;

        match std::fs::metadata(path) {
            Ok(meta) if meta.len() > MAX_DROP_AUDIO_BYTES => {
                self.client
                    .set_toast(tr_args("app.theAudioFileCouldNot", &[("value", &"> 50 MB")]));
                return;
            }
            Err(e) => {
                self.client
                    .set_toast(tr_args("app.theAudioFileCouldNot", &[("value", &e)]));
                return;
            }
            Ok(_) => {}
        }

        match std::fs::read(path) {
            Ok(bytes) => {
                let met = &self.client.ext.metronome;
                let payload = serde_json::json!({
                    "data": crate::protocol_ext::encode_base64(&bytes),
                    "fileName": file_name,
                    "tempoBpm": met.bpm.clamp(30.0, 300.0),
                    "timeSigNum": met.time_sig_num.max(1),
                    "timeSigDen": met.time_sig_den.max(1),
                    "patternType": "click",
                });
                self.proto.send("importRiffWav", payload);
                self.client
                    .set_toast(tr_args("app.importingIntoRiffLibrary", &[("fileName", &file_name)]));
            }
            Err(e) => self
                .client
                .set_toast(tr_args("app.theAudioFileCouldNot", &[("value", &e)])),
        }
    }

    pub fn import_blend_archive_path(&mut self, path: &str) {
        let Ok(bytes) = std::fs::read(path) else {
            self.client.set_toast(tr("app.couldNotReadNamzBlend"));
            return;
        };
        let Some((blend_json, resources)) = crate::protocol_ext::read_namz_archive(&bytes) else {
            self.client.set_toast(tr("app.invalidOrUnsupportedNamzBlend"));
            return;
        };
        let Some(mut blend_val) = blend_json.get("blend").cloned() else {
            self.client.set_toast(tr("app.blendArchiveIsMissingBlend"));
            return;
        };
        let mut id_map: std::collections::HashMap<String, String> = std::collections::HashMap::new();

        if let Some(res_arr) = blend_json.get("resources").and_then(|v| v.as_array()) {
            for r in res_arr {
                let file_name = r.get("fileName").and_then(|v| v.as_str()).unwrap_or("");
                let old_id = r.get("id").and_then(|v| v.as_str()).unwrap_or(file_name);
                let hash = r.get("hash").and_then(|v| v.as_str()).unwrap_or("");

                if !hash.is_empty() {
                    if let Some(existing) = self.client.resources.get("nam").and_then(|list| {
                        list.iter()
                            .find(|x| !x.content_hash.is_empty() && x.content_hash.eq_ignore_ascii_case(hash))
                    }) {
                        id_map.insert(old_id.to_string(), existing.id.clone());
                        continue;
                    }
                }

                if let Some(data) = resources.get(file_name) {
                    let stem: String = file_name
                        .chars()
                        .map(|c| {
                            if c.is_ascii_alphanumeric() {
                                c.to_ascii_lowercase()
                            } else {
                                '-'
                            }
                        })
                        .collect();
                    let new_id = format!(
                        "blend-import-{}-{}",
                        stem.trim_matches('-'),
                        std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|d| d.as_millis())
                            .unwrap_or(0)
                            % 1_000_000
                    );
                    id_map.insert(old_id.to_string(), new_id.clone());
                    self.proto.send(
                        "importRemoteResource",
                        serde_json::json!({
                            "provider": "blendArchive",
                            "resourceType": "nam",
                            "resourceId": new_id,
                            "name": r.get("name").and_then(|v| v.as_str()).unwrap_or(file_name),
                            "description": "",
                            "category": r.get("category").and_then(|v| v.as_str()).unwrap_or(""),
                            "subfolder": "blend-imports",
                            "fileName": file_name,
                            "hash": hash,
                            "metadata": { "provider": "blendArchive", "sourceFile": file_name },
                            "data": crate::protocol_ext::encode_base64(data),
                        }),
                    );
                }
            }
        }

        // Remap model resource IDs inside the blend definition and assign a fresh blend ID.
        if let Some(obj) = blend_val.as_object_mut() {
            let bname = obj
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or(tr("app.importedBlend"))
                .to_string();
            let new_blend_id = format!(
                "blend-{}",
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_millis())
                    .unwrap_or(0)
            );
            obj.insert("id".to_string(), serde_json::json!(new_blend_id));

            if let Some(models) = obj.get_mut("models").and_then(|v| v.as_array_mut()) {
                for m in models.iter_mut() {
                    if let Some(old) = m.as_str() {
                        if let Some(mapped) = id_map.get(old) {
                            *m = serde_json::json!(mapped);
                        }
                    }
                }
            }

            if let Some(maps) = obj.get_mut("modelMappings").and_then(|v| v.as_array_mut()) {
                for m in maps.iter_mut() {
                    if let Some(old) = m.get("modelId").and_then(|v| v.as_str()).map(str::to_string) {
                        if let Some(mapped) = id_map.get(&old) {
                            m["modelId"] = serde_json::json!(mapped);
                        }
                    }
                }
            }

            self.proto
                .send("saveBlendDefinition", serde_json::json!({ "blend": blend_val }));
            self.client
                .set_toast(tr_args("app.importedBlend2", &[("bname", &bname)]));
        }
    }

    /// While a saved loop plays, the faders are its settings: a move updates the loop, and the
    /// list is saved half a second after the last change (web UI practiceTool loop settings).
    fn sync_active_practice_loop(&mut self) {
        let pr = &mut self.client.ext.practice;

        if pr.looping {
            if let Some(i) = pr.active_loop_idx {
                let now = crate::model_ext::PracticeLoopSettings::of(pr);

                if let Some(l) = pr.saved_loops.get_mut(i) {
                    if l.settings.is_some() && l.settings != Some(now) {
                        l.settings = Some(now);
                        self.practice_loop_save_at = Some(Instant::now());
                    }
                }
            }
        }

        if self
            .practice_loop_save_at
            .is_some_and(|t| t.elapsed().as_millis() >= 500)
        {
            self.practice_loop_save_at = None;
            self.proto.save_practice_loops(&mut self.client);
        }
    }

    /// This UI's view as the host keeps it (under `uiViewState.rune`): the page and the tabs
    /// within it, so a restart or a reopened editor comes back where the user was. Settings is
    /// not a page to come back to: the page under it is saved instead.
    fn current_ui_view(&self) -> SavedRuneView {
        let page = if self.page == Page::Settings {
            self.page_before_settings
        } else {
            self.page
        };
        SavedRuneView {
            page: Some(page),
            tones_tab: Some(self.tones_tab),
            jam_section: Some(self.jam_section),
            jam_practice_tab: Some(self.jam_practice_tab),
            settings_tab: Some(self.settings_tab),
        }
    }

    /// The "Transition animations" setting: whether view, panel, and overlay changes may be animated.
    pub fn transition_animations(&self) -> bool {
        self.client.ext.setting_bool(
            app_config::UI_TRANSITION_ANIMATIONS,
            app_config::UI_TRANSITION_ANIMATIONS_DEFAULT,
        )
    }

    /// The startup update check, as the web UI makes it: once, after the settings have arrived,
    /// and only when "Check for updates on startup" (`app.updateCheckEnabled`) is on.
    fn maybe_check_for_updates(&mut self) {
        if self.update_check_done || !self.client.have_state {
            return;
        }

        self.update_check_done = true;

        let enabled = match self.client.ext.app_settings.get(app_config::APP_UPDATE_CHECK_ENABLED) {
            None => true,
            Some(v) => v.as_bool().unwrap_or_else(|| v.as_str() == Some("true")),
        };

        if enabled {
            self.proto
                .send("checkForUpdates", serde_json::json!({ "force": false }));
        }
    }

    /// Restores the saved view once, from the first `state` that carries one, then saves the view
    /// back to the host whenever it changes. Returns whether the view changed.
    fn sync_ui_view_state(&mut self) -> bool {
        let mut changed = false;

        if let Some(view) = self.client.pending_ui_view_state.take() {
            if !self.view_restored {
                self.view_restored = true;

                if let Some(saved) = SavedRuneView::from_view_state(&view) {
                    if let Some(page) = saved.page {
                        if self.page != Page::Settings {
                            self.page = page;
                        }

                        self.page_before_settings = page;
                    }

                    if let Some(v) = saved.tones_tab {
                        self.tones_tab = v;
                    }

                    if let Some(v) = saved.jam_section {
                        self.jam_section = v;
                    }

                    if let Some(v) = saved.jam_practice_tab {
                        self.jam_practice_tab = v;
                    }

                    if let Some(v) = saved.settings_tab {
                        self.settings_tab = v;
                    }

                    self.last_view_saved = Some(self.current_ui_view());
                    changed = true;
                }
            }
        }

        if !self.view_restored {
            return changed;
        }

        let view = self.current_ui_view();

        if self.last_view_saved != Some(view) {
            self.proto.send(
                "uiViewStateChanged",
                serde_json::json!({ "patch": { "rune": view.to_json() } }),
            );
            self.last_view_saved = Some(view);
        }

        changed
    }

    /// The longest `poll_engine` may wait to run again when nothing else asks for it.
    pub fn poll_interval(&self) -> std::time::Duration {
        let sg = &self.client.ext.scale_guide;
        let pt_tab_playing = self.client.ext.practice.transport == "playing"
            && self.page == Page::Jam
            && self.jam_section == 4
            && self.jam_practice_tab == 1
            && !self.client.ext.practice.tab_data_base64.is_empty();
        // The Scale Guide lights notes as they sound; the Practice Tab cursor tracks playback.
        let ms = if (sg.playing && !sg.play_notes.is_empty()) || pt_tab_playing {
            33
        } else if self.signal_flow.releasing() {
            100
        } else {
            250
        };
        std::time::Duration::from_millis(ms)
    }

    pub fn poll_engine(&mut self) -> bool {
        let drain = self.proto.drain_with_kind(&mut self.client);
        let mut should_repaint = drain.state_changed;
        self.missing_check_due |= drain.other_messages;

        // Fire Tier-2 startup requests once the first `state` has arrived so Frame 1 renders the
        // complete signal chain ahead of preset lists, folders, setlists, and looper metadata.
        if !self.deferred_startup_sent && self.client.have_state {
            self.deferred_startup_sent = true;
            self.proto.start_deferred();
        }

        if drain.state_changed {
            let saved = self.client.ext.app_settings.get(app_config::RESOURCES_SAVED_FILTERS);

            if let Some(upgraded) = saved_filters::upgraded(saved) {
                self.proto
                    .set_app_setting(&mut self.client, app_config::RESOURCES_SAVED_FILTERS, upgraded);
            }
        }

        if self.update_preset_rows_ahead(Instant::now()) {
            should_repaint = true;
        }

        if let Some(url) = self.client.ext.pending_open_url.take() {
            self.proto.open_url(&url);
        }

        if let Some(picked_path) = self.client.ext.t3k_audio_picked_path.take() {
            self.t3k_audio_file_path = TextEdit::new(&picked_path);
            self.client.ext.t3k_audio_error.clear();
            self.client.ext.t3k_audio_seed_model = None;

            if let Some(dur) = probe_wav_duration_secs(&picked_path) {
                self.t3k_audio_start_sec = 0.0;
                self.t3k_audio_end_sec = dur.clamp(2.0, 15.0);
            }

            should_repaint = true;
        }

        if self.client.ext.t3k_fav_needs_refresh {
            self.client.ext.t3k_fav_needs_refresh = false;
            self.proto.send("refreshTone3000OAuth", serde_json::json!({}));
        }

        if self.client.ext.t3k_fav_retry_after_refresh
            && !self.client.ext.t3k_auth_expired
            && self.client.ext.t3k_oauth.status == "connected"
            && !self
                .client
                .ext
                .setting_str(crate::app_config::TONE3000_OAUTH_ACCESS_TOKEN, "")
                .is_empty()
        {
            self.client.ext.t3k_fav_retry_after_refresh = false;
            self.client
                .ext
                .t3k_query_cache
                .retain(|k, _| !k.starts_with("t3k:favorites:"));
            self.proto
                .fetch_tone3000_with_creator(&mut self.client, "favorites", "", "popular", "all", "");
            should_repaint = true;
        }

        if let Some(arrived_tid) = self.client.ext.t3k_models_arrived_for.take() {
            if let Some(sel) = &self.client.ext.t3k_selected_tone {
                if sel.id == arrived_tid {
                    for m in &sel.models {
                        if !m.download_url.is_empty() {
                            self.tones_t3k_selected_models.insert(m.id.clone());
                        }
                    }

                    should_repaint = true;
                }
            }
        }

        if self.client.ext.community_pack_saved_close {
            self.client.ext.community_pack_saved_close = false;
            self.ts_pack_modal_open = false;
            self.proto.ts_fetch_my_packs(&self.client);

            if self.tones_community_section == 1 || self.tones_community_section == 3 {
                let sec = if self.tones_community_section == 1 {
                    "packs"
                } else {
                    "mine"
                };
                let q = self.tones_community_search.text.clone();
                self.proto.fetch_community(&mut self.client, sec, &q);
            }

            should_repaint = true;
        }

        if self.client.ext.community_profile_saved_close {
            self.client.ext.community_profile_saved_close = false;
            self.ts_profile_modal_open = false;
            should_repaint = true;
        }

        if self.client.ext.community_auth_just_verified {
            self.client.ext.community_auth_just_verified = false;
            self.proto
                .tone_sharing_action(serde_json::json!({ "action": "getConsent" }));
            self.proto.ts_fetch_my_packs(&self.client);

            if self.tones_community_section == 3 {
                let q = self.tones_community_search.text.clone();
                self.proto.fetch_community(&mut self.client, "mine", &q);
            }

            should_repaint = true;
        }

        // Output Status 500 ms display smoothing (matching WebView DspStatusAverager)
        if self.output_status_flyout_open {
            let need_refresh = self
                .client
                .ext
                .output_status_smoothed
                .updated_at
                .is_none_or(|t| t.elapsed().as_millis() >= 500);

            if need_refresh {
                let o = self.client.telemetry.output;
                let dp = &self.client.ext.dsp_perf;
                let l = &dp.output_loudness;
                self.client.ext.output_status_smoothed = crate::model_ext::OutputStatusSmoothed {
                    peak_db: o.peak_db,
                    rms_db: o.rms_db,
                    dsp_load_percent: dp.dsp_load_percent,
                    peak_dsp_load_percent: dp.peak_dsp_load_percent,
                    total_processing_us: dp.total_processing_us,
                    total_latency_samples: dp.total_latency_samples,
                    sample_rate: dp.sample_rate,
                    momentary: l.momentary,
                    short_term: l.short_term,
                    integrated: l.integrated,
                    updated_at: Some(Instant::now()),
                };
                should_repaint = true;
            }
        }

        if let Some(deep_link) = self.client.ext.pending_deep_link.take() {
            self.close_all_popovers();
            self.page = Page::Tones;
            self.tones_tab = 0;
            self.client.ext.community_deep_link_filter = deep_link.clone();
            self.tones_community_search = TextEdit::new(&deep_link);
            self.client
                .set_toast(tr_args("app.openingSharedTone", &[("deepLink", &deep_link)]));
            self.proto.fetch_community(&mut self.client, "presets", &deep_link);
            should_repaint = true;
        }

        // Complete "Import & create blend" once all queued TONE3000 model imports finish
        if self.client.ext.pending_blend_import.as_ref().is_some_and(|p| p.ready) {
            if let Some(pbi) = self.client.ext.pending_blend_import.take() {
                if !pbi.imported_model_ids.is_empty() {
                    let mappings: Vec<crate::model_ext::BlendModelMapping> = pbi
                        .imported_model_ids
                        .iter()
                        .enumerate()
                        .map(|(i, mid)| {
                            let val = if pbi.imported_model_ids.len() > 1 {
                                (i as f64 / (pbi.imported_model_ids.len() - 1) as f64) * 10.0
                            } else {
                                5.0
                            };
                            let mut params = std::collections::BTreeMap::new();
                            params.insert("gain".to_string(), val);
                            crate::model_ext::BlendModelMapping {
                                resource_id: mid.clone(),
                                name: self
                                    .client
                                    .find_library_resource("nam", mid)
                                    .map(|r| r.name.clone())
                                    .unwrap_or_else(|| mid.clone()),
                                parameter_id: "gain".to_string(),
                                parameter_value: val,
                                parameters: params,
                                level_trim_db: 0.0,
                            }
                        })
                        .collect();
                    let draft = crate::model_ext::BlendDefinition {
                        id: format!(
                            "blend-{}",
                            std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .map(|d| d.as_millis())
                                .unwrap_or(1)
                        ),
                        name: pbi.title.clone(),
                        category: if pbi.category.is_empty() {
                            "amp".to_string()
                        } else {
                            pbi.category
                        },
                        mode: "interpolate".to_string(),
                        axis: "params".to_string(),
                        factory: false,
                        parameters: vec!["gain".to_string()],
                        models: pbi.imported_model_ids,
                        tone_group_id: String::new(),
                        tone_group_title: String::new(),
                        model_mappings: mappings,
                    };
                    crate::ui::designers::open_blend_editor(self, draft);
                    self.client
                        .set_toast(tr_args("app.blendReadyToArrangeSave", &[("title", &pbi.title)]));
                    should_repaint = true;
                }
            }
        }

        if !self.layout_prefs_hydrated && !self.client.ext.app_settings.is_empty() {
            self.layout_prefs_hydrated = true;
            self.controls_collapsed = self.client.ext.setting_bool(
                app_config::UI_CONTROLS_COLLAPSED,
                app_config::UI_CONTROLS_COLLAPSED_DEFAULT,
            );
            self.chain_collapsed = self
                .client
                .ext
                .setting_bool(app_config::UI_CHAIN_COLLAPSED, app_config::UI_CHAIN_COLLAPSED_DEFAULT);

            if let Some(h) = self
                .client
                .ext
                .app_settings
                .get(app_config::UI_SIGNAL_PATH_HEIGHT)
                .and_then(|v| v.as_f64())
            {
                self.chain_area_height = (h as f32).clamp(110.0, 420.0);
            }

            if let Some(pui) = self
                .client
                .ext
                .app_settings
                .get(app_config::JAM_PLAYER_UI)
                .and_then(|v| v.as_object())
            {
                if let (Some(x), Some(y)) = (
                    pui.get("x").and_then(|v| v.as_f64()),
                    pui.get("y").and_then(|v| v.as_f64()),
                ) {
                    self.backing_player_pos = [x as f32, y as f32];
                }

                if let Some(m) = pui.get("minimized").and_then(|v| v.as_bool()) {
                    self.backing_player_minimized = m;
                }
            }

            if let Some(sc) = self
                .client
                .ext
                .app_settings
                .get(app_config::JAM_SEARCH_CACHE)
                .and_then(|v| v.as_object())
            {
                if let Some(q) = sc.get("query").and_then(|v| v.as_str()) {
                    if self.jam_backing_search.text.is_empty() && !q.is_empty() {
                        self.jam_backing_search = TextEdit::new(q);
                    }
                }

                if self.client.ext.backing_tracks.is_empty() {
                    if let Some(arr) = sc.get("items").and_then(|v| v.as_array()) {
                        self.client.ext.backing_tracks = arr
                            .iter()
                            .filter_map(|it| {
                                let vid = it.get("videoId").and_then(|v| v.as_str())?.to_string();
                                Some(crate::model_ext::BackingTrackVideo {
                                    video_id: vid,
                                    title: it
                                        .get("title")
                                        .and_then(|v| v.as_str())
                                        .unwrap_or(tr("common.backingTrack"))
                                        .to_string(),
                                    channel: it.get("channel").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                                    thumbnail_url: it
                                        .get("thumbnailUrl")
                                        .and_then(|v| v.as_str())
                                        .unwrap_or("")
                                        .to_string(),
                                })
                            })
                            .collect();
                    }
                }
            }

            self.proto.send_window_chrome_for_theme(&self.client.theme);
        }

        if let Some(cache_val) = self.client.ext.backing_search_cache_pending.take() {
            self.proto
                .set_app_setting(&mut self.client, app_config::JAM_SEARCH_CACHE, cache_val);
        }

        if self.layout_designer_saving {
            if let Some(res) = self.client.ext.layout_save_status.take() {
                self.layout_designer_saving = false;

                match res {
                    Ok(_) => {
                        self.layout_designer_save_error.clear();
                        self.layout_designer_open = false;
                    }
                    Err(err) => {
                        self.layout_designer_save_error = err;
                    }
                }
            }
        }

        self.sync_scale_guide_listen();
        self.sync_looper_enabled();
        // Keep the looper title field in sync whenever a saved loop project loads or resets.
        let lp_sig = format!(
            "{}|{}",
            self.client.ext.looper.project_id, self.client.ext.looper.project_title
        );

        if lp_sig != self.last_looper_project_sig {
            self.last_looper_project_sig = lp_sig;

            if !self.looper_title_edit.focused {
                self.looper_title_edit = TextEdit::new(self.client.ext.looper.project_title.trim());
            }
        }

        // Pre-fill the Riff Library path input from the engine's current storage path when empty & unfocused.
        if !self.riff_library_path_edit.focused
            && self.riff_library_path_edit.text.trim().is_empty()
            && !self.client.ext.riffs.storage_path.trim().is_empty()
        {
            self.riff_library_path_edit = TextEdit::new(self.client.ext.riffs.storage_path.trim());
            should_repaint = true;
        }

        // Close the Input Level Training modal only after the engine confirms the save succeeded.
        if self.client.ext.input_levelling.save_succeeded {
            self.client.ext.input_levelling.save_succeeded = false;

            if self.input_levelling_modal_open {
                self.input_levelling_modal_open = false;
                self.proto.send("stopInputLevellingTraining", serde_json::json!({}));
                should_repaint = true;
            }
        }

        let want_audio_levels =
            self.page == Page::Settings && self.settings_tab == 1 && self.client.ext.environment.audio_device_settings;

        if !want_audio_levels && self.watching_audio_levels {
            self.watching_audio_levels = false;
            self.proto
                .audio_device_action("watchLevels", serde_json::json!({ "enabled": false }));
        }

        self.autoload_community_feed();
        self.autoload_tone3000_discover();
        self.autoload_backing_tracks();
        self.sync_youtube_player();
        self.sync_practice_tab_view();
        self.maybe_check_for_updates();

        if self.sync_remote_images() {
            should_repaint = true;
        }

        if !self.tones_local_setlist_synced && self.client.have_state {
            self.tones_local_setlist_synced = true;
            self.tones_local_setlist_open = self.client.ext.setting_bool(
                app_config::TONES_LOCAL_SETLIST_PANEL,
                app_config::TONES_LOCAL_SETLIST_PANEL_DEFAULT,
            );
            self.tones_community_list_view = self.client.ext.setting_str(
                app_config::TONE_SHARING_FEED_LAYOUT,
                app_config::TONE_SHARING_FEED_LAYOUT_DEFAULT,
            ) == "list";
            should_repaint = true;
        }

        // Auto-load the last Practice Tool project only when the user actually visits the
        // Practice Tool tab (matching WebView's `maybeAutoLoadLastPracticeToolProject`), never
        // on Play startup where it would overwrite the active preset and decode audio eagerly.
        if !self.pt_last_project_restored && self.client.have_state && self.page == Page::Jam && self.jam_section == 4 {
            self.pt_last_project_restored = true;

            if self.client.ext.practice.file_path.is_empty() {
                let last_id = self
                    .client
                    .ext
                    .setting_str(crate::practice_projects::LAST_PROJECT_KEY, "");

                if !last_id.is_empty() && crate::practice_projects::list(self).iter().any(|p| p.id == last_id) {
                    self.recall_practice_project(&last_id);
                    should_repaint = true;
                }
            }
        }

        // Auto-select all downloadable models once when a TONE3000 tone's models arrive (matching WebView initialTone3000ModelSelection)
        if let Some(tone) = &self.client.ext.t3k_selected_tone {
            if !tone.models.is_empty() && self.t3k_autoselected_tone_id != tone.id {
                self.t3k_autoselected_tone_id = tone.id.clone();

                for m in &tone.models {
                    if !m.download_url.is_empty() {
                        self.tones_t3k_selected_models.insert(m.id.clone());
                    }
                }

                should_repaint = true;
            }
        } else if !self.t3k_autoselected_tone_id.is_empty() {
            self.t3k_autoselected_tone_id.clear();
        }

        if self.check_missing_resources() {
            should_repaint = true;
        }

        // Host-requested Settings open (`openSettings`)
        if self.client.pending_open_settings {
            self.client.pending_open_settings = false;

            if self.page != Page::Settings {
                self.page_before_settings = self.page;
                self.page = Page::Settings;
            }

            should_repaint = true;
        }

        // Host/MIDI-triggered Tuner open/close (`tunerStarted` / `tunerStopped`)
        if let Some(open) = self.client.ext.pending_tuner_modal.take() {
            if self.tuner_modal_open != open {
                self.tuner_modal_open = open;
                should_repaint = true;
            }
        }

        // Imported custom layout (`layoutImported`)
        if let Some((et, lid, lv)) = self.client.ext.pending_imported_layout.take() {
            crate::ui::designers::load_imported_layout_into_designer(self, &et, &lid, lv);
            should_repaint = true;
        }

        // Deferred Composite Editor open after `openCompositeForEdit` completes
        if let Some(target_id) = self.pending_composite_edit_id.clone() {
            if self.client.ext.composite_edit.active && self.client.ext.composite_edit.composite_id == target_id {
                self.pending_composite_edit_id = None;
                self.page = Page::Chain;
                crate::ui::designers::open_composite_editor_for_active(self, &target_id);
                should_repaint = true;
            }
        }

        if self.sync_ui_view_state() {
            should_repaint = true;
        }

        self.sync_active_practice_loop();
        self.apply_pending_practice_project();
        let sg_visible = self.page == Page::Jam && self.jam_section == 2;

        if sg_visible && !self.scale_guide_was_visible {
            if !self.scale_guide_catalog_requested {
                self.scale_guide_catalog_requested = true;
                self.proto
                    .send("scaleGuide", serde_json::json!({ "action": "catalog" }));
            }

            self.proto.scale_guide_view_if_changed(&self.client.ext.scale_guide);
        }

        self.scale_guide_was_visible = sg_visible;

        // Hydrate full resource usage/storage stats and local-folder index stats lazily once
        // the user opens a panel that shows them.
        let in_library_or_picker = (self.page == Page::Tones && self.tones_tab == 3) || self.resource_picker.is_some();
        let in_settings_resources = self.page == Page::Settings && (self.settings_tab == 0 || self.settings_tab == 4);

        if self.client.have_state && (in_library_or_picker || in_settings_resources) {
            if !self.resource_library_usage_requested {
                self.resource_library_usage_requested = true;
                self.proto.send("requestResourceLibrary", serde_json::json!({}));
            }

            if in_library_or_picker && !self.local_index_status_requested {
                self.local_index_status_requested = true;
                self.proto.send("getLocalIndexStatus", serde_json::json!({}));
            }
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

        // Debounced live Community search (300 ms after typing stops, matching WebView).
        if self.page == Page::Tones
            && self.tones_tab == 0
            && self.tones_community_section == 0
            && self.client.ext.community_deep_link_filter.is_empty()
        {
            if self.tones_community_search.text != self.tones_community_search_last_seen {
                self.tones_community_search_last_seen = self.tones_community_search.text.clone();
                self.tones_community_search_changed_at = Some(Instant::now());
            }

            if let Some(ts) = self.tones_community_search_changed_at {
                if ts.elapsed() >= std::time::Duration::from_millis(300) {
                    self.tones_community_search_changed_at = None;
                    let q = self.tones_community_search.text.clone();

                    if q.trim() != self.tones_community_search_executed.trim() {
                        self.tones_community_search_executed = q.clone();
                        self.client.ext.community_page = 1;
                        self.proto.fetch_community(&mut self.client, "items", &q);
                        should_repaint = true;
                    }
                }
            }
        }

        // Validate persisted Tone Sharing session on startup / session change
        let sid = self.client.ext.setting_str(app_config::TONE_SHARING_SESSION_ID, "");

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

        // Scale Guide Play lights each note as it sounds and advances a progression's active
        // chord/arpeggio as each chord comes due, so keep drawing while it plays.
        if self.client.ext.scale_guide.playing && !self.client.ext.scale_guide.play_notes.is_empty() {
            if sg_visible {
                let chord = self.client.ext.scale_guide.playback_chord();

                if chord != self.client.ext.scale_guide.play_last_chord {
                    self.client.ext.scale_guide.play_last_chord = chord;

                    if let Some(next) = chord {
                        let count = self.client.ext.scale_guide.progression_chords.len() as i32;

                        if count > 0 {
                            let wrapped = next.rem_euclid(count);

                            if wrapped != self.client.ext.scale_guide.progression_step {
                                self.client.ext.scale_guide.progression_step = wrapped;
                                self.proto.scale_guide_view(&self.client.ext.scale_guide);
                            }
                        }
                    }
                }
            }

            should_repaint = true;
        }

        // Auto-dismiss detected other-input signal hint after 8 seconds (unless hovered)
        if self.client.ext.other_input_hint.suggested_mode.is_some() && !self.client.ext.other_input_hint.hovered {
            if let Some(shown_at) = self.client.ext.other_input_hint.shown_at {
                if shown_at.elapsed() >= std::time::Duration::from_millis(8000) {
                    self.hide_other_input_hint();
                    should_repaint = true;
                }
            }
        }

        // Throttle high-frequency telemetry-only repaints (~24 Hz) and skip them behind heavy modals
        if drain.levels_changed {
            self.live_levels.update(&self.client.telemetry);
        }

        if self.tuner_modal_open && drain.tuner_changed {
            // Tuner readings are already engine-paced (~23 Hz); repaint every one so level
            // telemetry never beat-skips pitch updates.
            should_repaint = true;
        }

        self.signal_flow.update(&self.client, Instant::now());
        let view_shows_change = drain.telemetry_changed || (drain.levels_changed && self.live_levels.read_by_view());

        if view_shows_change && !should_repaint {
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

        if drain.state_changed || drain.telemetry_changed || drain.levels_changed {
            if drain.state_changed {
                if let Some(prev_ids) = &self.pending_select_new_node {
                    let added_id = self.client.active_preset.as_ref().and_then(|p| {
                        p.graph
                            .nodes
                            .iter()
                            .find(|n| {
                                n.id != crate::model::INPUT_NODE_ID
                                    && n.id != crate::model::OUTPUT_NODE_ID
                                    && !prev_ids.contains(&n.id)
                            })
                            .map(|n| n.id.clone())
                    });

                    if let Some(new_id) = added_id {
                        self.pending_select_new_node = None;
                        self.select_node(new_id);
                    }
                }
            }

            self.ensure_valid_selection();
            self.request_response_if_needed();
            // Auto-apply Gate Learn threshold when engine reports "done" (guarded against preset switch)
            let gl = &self.client.ext.gate_learn;

            if gl.state == "done" {
                let sig = format!(
                    "{}:{}:{:.2}:{}",
                    gl.scope,
                    gl.node_id,
                    gl.threshold_db,
                    gl.bands_threshold_db.len()
                );
                let same_preset =
                    self.gate_learn_preset_id.is_empty() || self.gate_learn_preset_id == self.client.active_preset_id;

                if sig != self.gate_learn_applied_sig && same_preset {
                    self.gate_learn_applied_sig = sig;

                    if gl.scope == "global" || gl.node_id == "global_gate" {
                        self.client.global_chain.gate_threshold_db = gl.threshold_db;
                        self.proto
                            .set_global_chain_param("gate.threshold", serde_json::json!(gl.threshold_db));
                    } else if !gl.node_id.is_empty() {
                        let nid = gl.node_id.clone();
                        let bands = gl.bands_threshold_db.clone();
                        let thr = gl.threshold_db;

                        if !bands.is_empty() {
                            for (i, bt) in bands.iter().enumerate() {
                                self.proto
                                    .set_node_param(&mut self.client, &nid, &format!("threshold{}", i + 1), *bt);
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
                let items = crate::ui::control_bar::output_status_shown_items(self);

                if items
                    .iter()
                    .any(|k| matches!(k.as_str(), "momentary" | "shortTerm" | "integrated"))
                {
                    self.proto.watch_loudness("output", "");
                }
            }

            if self.page == Page::Settings
                && self.settings_tab == 1
                && self.client.ext.environment.audio_device_settings
            {
                self.watching_audio_levels = true;
                self.proto
                    .audio_device_action("watchLevels", serde_json::json!({ "enabled": true }));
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
                let (scope, folder_path, library_filter) = if let Some(fp) =
                    self.tones_lib_source.strip_prefix("folder:")
                {
                    let dir = if !self.tones_lib_browse_dir.is_empty() && self.tones_lib_browse_dir.starts_with(fp) {
                        self.tones_lib_browse_dir.as_str()
                    } else {
                        fp
                    };
                    ("subfolders", dir, "")
                } else if self.tones_lib_source == "all_folders" {
                    ("all", "", "")
                } else {
                    ("all", "", "notIn")
                };
                let tags = crate::ui::tones::library_query_tags(self);

                let index_kind = match self.tones_lib_kind.as_str() {
                    "nam" | "ir" => self.tones_lib_kind.as_str(),
                    "cat:cab" | "cat:reverb" => "ir",
                    k if k.starts_with("cat:") => "nam",
                    _ => "all",
                };

                let index_sort = match self.tones_lib_sort.as_str() {
                    "modified" | "newest" => "modified",
                    "size" => "size",
                    _ => "name",
                };

                let sig = format!(
                    "tlib|{}|{}|{}|{}|{}|{}|{}|{}|{}",
                    scope,
                    folder_path,
                    library_filter,
                    index_kind,
                    index_sort,
                    self.tones_lib_search.text.trim(),
                    tags.join(","),
                    self.tones_lib_arch,
                    self.tones_lib_favorites_only,
                );

                if sig != self.client.ext.local_index.last_query_sig {
                    self.client.ext.local_index.last_query_sig = sig;
                    self.tones_lib_page = 0;
                    self.proto.query_local_index(
                        &mut self.client,
                        scope,
                        folder_path,
                        self.tones_lib_search.text.trim(),
                        index_kind,
                        library_filter,
                        self.tones_lib_favorites_only,
                        index_sort,
                        &tags,
                        0,
                        200,
                    );
                }
            }
        }

        // 2. Resource Picker modal (0 = consolidated Library + Folders rail, 1 = TONE3000)
        if let Some(rp) = self.resource_picker.clone() {
            if self.resource_picker_tab == 0 {
                let needs_index =
                    self.rp_source == "all" || self.rp_source == "all_folders" || self.rp_source.starts_with("folder:");

                if needs_index {
                    let lim = self.rp_index_limit.max(120);
                    let (src, folder) = if let Some(fp) = self.rp_source.strip_prefix("folder:") {
                        let active_dir = if !self.rp_browse_dir.is_empty() {
                            self.rp_browse_dir.as_str()
                        } else {
                            fp
                        };
                        ("folder", active_dir)
                    } else {
                        ("all", "")
                    };

                    let sort = match self.rp_sort.as_str() {
                        "newest" | "modified" => "modified",
                        "size" => "size",
                        _ => "name",
                    };

                    let sig = format!(
                        "rp|{}|{}|{}|{}|{}|{}|{}|{}",
                        rp.resource_type,
                        self.rp_source,
                        folder,
                        self.resource_search.text.trim(),
                        self.rp_favorites_only,
                        sort,
                        self.rp_tag_filter,
                        lim
                    );

                    if sig != self.resource_picker_index_sig {
                        self.resource_picker_index_sig = sig;
                        self.client.ext.local_index.last_query_sig.clear();
                        let tags: Vec<String> = if self.rp_tag_filter.is_empty() {
                            Vec::new()
                        } else {
                            vec![self.rp_tag_filter.clone()]
                        };
                        let library_filter = if self.rp_source == "all" { "notIn" } else { "" };
                        self.proto.query_local_index(
                            &mut self.client,
                            src,
                            folder,
                            self.resource_search.text.trim(),
                            &rp.resource_type,
                            library_filter,
                            self.rp_favorites_only,
                            sort,
                            &tags,
                            0,
                            lim,
                        );
                    }
                }
            } else if self.resource_picker_tab == 1 {
                let mode = if self.rp_t3k_mode == 1 { "favorites" } else { "search" };
                let q = self.resource_search.text.trim().to_string();
                let cat = if self.rp_t3k_category.is_empty() {
                    if rp.resource_type == "ir" {
                        "ir".to_string()
                    } else {
                        "amp".to_string()
                    }
                } else {
                    self.rp_t3k_category.clone()
                };
                let sort = self.rp_t3k_sort.clone();
                let arch = self.client.ext.t3k_arch.clone();
                let page = self.client.ext.t3k_page.max(1);
                let sig = format!("rp-t3k|{mode}|{cat}|{sort}|{arch}|{page}");

                if sig != self.rp_t3k_sig && !self.client.ext.t3k_loading {
                    self.rp_t3k_sig = sig;
                    self.proto.fetch_tone3000(&mut self.client, mode, &q, &sort, &cat);
                }
            }
        }
    }

    /// Listens only while the Scale Guide is on screen and its Listen is on, with chroma in Chords
    /// mode, as the WebView's syncListening; leaving the page stops the engine listening.
    /// Opening Tones > Community loads its feed once, as the WebView does; Refresh loads again.
    fn autoload_community_feed(&mut self) {
        if self.community_autoloaded || self.page != Page::Tones || self.tones_tab != 0 {
            return;
        }

        self.community_autoloaded = true;
        let ext = &self.client.ext;

        if ext.community_items.is_empty() && !ext.community_loading {
            self.proto.fetch_community(&mut self.client, "items", "");
        }
    }

    fn autoload_tone3000_discover(&mut self) {
        if self.t3k_autoloaded || self.page != Page::Tones || self.tones_tab != 2 {
            return;
        }

        self.t3k_autoloaded = true;

        if self.tones_t3k_mode == 0
            && self.client.ext.t3k_discover_tones.is_empty()
            && !self.client.ext.t3k_discover_loading
        {
            self.proto.fetch_tone3000_discover(&mut self.client, false);
        }
    }

    fn autoload_backing_tracks(&mut self) {
        if self.backing_autoloaded || self.page != Page::Jam || self.jam_section != 0 {
            return;
        }

        if !self.client.have_state {
            return;
        }

        self.backing_autoloaded = true;

        if self.client.ext.backing_tracks.is_empty() && !self.client.ext.backing_loading {
            let api_key = self.client.ext.setting_str(app_config::JAM_YOUTUBE_API_KEY, "");

            if !api_key.trim().is_empty() {
                let q = self.jam_backing_search.text.clone();
                self.proto.fetch_backing_tracks(&mut self.client, &q);
            }
        }
    }

    fn is_webview_overlay_occluded(&self) -> bool {
        self.is_heavy_modal_open()
            || self.dropdown.is_some()
            || self.gate_settings_flyout_open
            || self.output_status_flyout_open
            || self.input_mode_flyout_open
            || self.input_levelling_flyout_open
            || self.bpm_popover_open
            || self.sg_setup_open
            || self.context_menu.is_some()
    }

    /// Synchronises the native WebView2 child window for the floating Jam YouTube player.
    fn sync_youtube_player(&mut self) {
        // Only Windows has a web view to play it in here: the browser does elsewhere.
        if cfg!(any(target_os = "macos", target_os = "linux")) {
            if std::mem::take(&mut self.backing_player_open) {
                if let Some(track) = self.client.ext.active_backing_track.take() {
                    let id = track.video_id.trim();
                    self.proto
                        .open_url(&format!("{}?v={id}", app_config::LINK_YOUTUBE_WATCH));
                }
            }

            return;
        }

        let overlay_occluded = self.is_webview_overlay_occluded();

        let (url, rect, visible) = if self.backing_player_open {
            if let Some(vid) = &self.client.ext.active_backing_track {
                let embed_url = format!("{}?v={}", app_config::LINK_YOUTUBE_EMBED, vid.video_id.trim());
                let r = self.backing_player_viewport.unwrap_or([
                    (self.viewport[0] - 400.0).max(16.0),
                    (self.viewport[1] - 280.0).max(60.0),
                    380.0,
                    214.0,
                ]);
                let vis = !self.backing_player_minimized && !overlay_occluded && r[2] > 20.0 && r[3] > 20.0;
                (embed_url, r, vis)
            } else {
                (String::new(), [0.0; 4], false)
            }
        } else {
            (String::new(), [0.0; 4], false)
        };

        let sig = format!(
            "{}|{}|{}|{}|{}|{}",
            url,
            rect[0].round() as i32,
            rect[1].round() as i32,
            rect[2].round() as i32,
            rect[3].round() as i32,
            visible as u8
        );

        if sig != self.last_yt_player_sig {
            self.last_yt_player_sig = sig;
            self.proto
                .set_youtube_player(&url, rect[0], rect[1], rect[2], rect[3], visible);
        }
    }

    /// Synchronises only the native alphaTab WebView2 bounds (called both from `on_layout_tx` on
    /// scroll/resize and from `sync_practice_tab_view`).
    pub fn sync_practice_tab_bounds(&mut self) {
        if cfg!(any(target_os = "macos", target_os = "linux")) {
            return;
        }

        let pt = &self.client.ext.practice;
        let has_tab = !pt.tab_data_base64.is_empty() && !pt.tab_webview_unavailable;
        let wanted = self.page == Page::Jam
            && self.jam_section == 4
            && self.jam_practice_tab == 1
            && has_tab
            && !self.is_webview_overlay_occluded();

        let (rect, visible) = if wanted {
            if let Some(slot) = self.practice_tab_sync.viewport {
                let clip =
                    self.practice_tab_sync
                        .scroll_viewport
                        .unwrap_or([0.0, 0.0, self.viewport[0], self.viewport[1]]);
                let left = slot[0].max(clip[0]).max(0.0);
                let top = slot[1].max(clip[1]).max(0.0);
                let right = (slot[0] + slot[2]).min(clip[0] + clip[2]).min(self.viewport[0]);
                let bottom = (slot[1] + slot[3]).min(clip[1] + clip[3]).min(self.viewport[1]);
                let w = (right - left).max(0.0);
                let h = (bottom - top).max(0.0);
                let z = self.client.zoom.max(0.25);
                ([left * z, top * z, w * z, h * z], w >= 40.0 && h >= 40.0)
            } else {
                ([0.0; 4], false)
            }
        } else {
            ([0.0; 4], false)
        };

        let sig = format!(
            "{}|{}|{}|{}|{}",
            rect[0].round() as i32,
            rect[1].round() as i32,
            rect[2].round() as i32,
            rect[3].round() as i32,
            visible as u8
        );

        if sig != self.practice_tab_sync.last_bounds_sig {
            self.practice_tab_sync.last_bounds_sig = sig;
            self.proto.send(
                "runePracticeTab",
                serde_json::json!({
                    "action": "bounds",
                    "x": rect[0],
                    "y": rect[1],
                    "w": rect[2],
                    "h": rect[3],
                    "visible": visible,
                }),
            );
        }
    }

    /// Synchronises the native Win32 WebView2 alphaTab tablature host (score load, track, staves,
    /// cursor tick, beat-click seek, and bounds).
    fn sync_practice_tab_view(&mut self) {
        if let Some(sec) = self.client.ext.practice.pending_tab_seek_sec.take() {
            self.pt_last_click_sec = Some(sec);
            self.proto
                .practice_cmd("seekPracticeToolFile", serde_json::json!({ "seconds": sec }));
        }

        if cfg!(any(target_os = "macos", target_os = "linux")) {
            if !self.client.ext.practice.tab_data_base64.is_empty() {
                self.client.ext.practice.tab_webview_unavailable = true;
            }

            return;
        }

        let has_data = !self.client.ext.practice.tab_data_base64.is_empty();

        if !has_data {
            if self.practice_tab_sync.last_loaded_gen != 0 {
                self.practice_tab_sync.last_loaded_gen = 0;
                self.practice_tab_sync.last_bounds_sig.clear();
                self.proto
                    .send("runePracticeTab", serde_json::json!({ "action": "clear" }));
            } else {
                self.sync_practice_tab_bounds();
            }

            return;
        }

        let tab_gen = self.client.ext.practice.tab_generation;
        let track_idx = self.client.ext.practice.tab_track_idx;
        let staves = self.client.ext.practice.tab_staves.clone();

        if tab_gen != self.practice_tab_sync.last_loaded_gen && !self.client.ext.practice.tab_webview_unavailable {
            self.practice_tab_sync.last_loaded_gen = tab_gen;
            self.practice_tab_sync.last_track_idx = track_idx;
            self.practice_tab_sync.last_staves = staves.clone();
            self.practice_tab_sync.last_pos_ms = -1;
            let data = self.client.ext.practice.tab_data_base64.clone();
            self.proto.send(
                "runePracticeTab",
                serde_json::json!({
                    "action": "load",
                    "generation": tab_gen,
                    "data": data,
                    "trackIdx": track_idx,
                    "staves": staves,
                }),
            );
        } else if !self.client.ext.practice.tab_webview_unavailable {
            if track_idx != self.practice_tab_sync.last_track_idx {
                self.practice_tab_sync.last_track_idx = track_idx;
                self.proto.send(
                    "runePracticeTab",
                    serde_json::json!({
                        "action": "setTrack",
                        "trackIdx": track_idx,
                    }),
                );
            }

            if staves != self.practice_tab_sync.last_staves {
                self.practice_tab_sync.last_staves = staves.clone();
                self.proto.send(
                    "runePracticeTab",
                    serde_json::json!({
                        "action": "setStaves",
                        "staves": staves,
                    }),
                );
            }
        }

        self.sync_practice_tab_bounds();

        let visible_tab = self.page == Page::Jam
            && self.jam_section == 4
            && self.jam_practice_tab == 1
            && !self.client.ext.practice.tab_webview_unavailable
            && !self.is_webview_overlay_occluded();

        if visible_tab && self.client.ext.practice.duration_sec > 0.0 {
            let pos_ms = (self.client.ext.practice.position_sec * 1000.0).round() as i64;
            let dur_ms = (self.client.ext.practice.duration_sec * 1000.0).round() as i64;
            let playing = self.client.ext.practice.transport == "playing";

            if playing != self.practice_tab_sync.last_playing
                || (pos_ms - self.practice_tab_sync.last_pos_ms).abs() >= 30
            {
                self.practice_tab_sync.last_playing = playing;
                self.practice_tab_sync.last_pos_ms = pos_ms;
                self.proto.send(
                    "runePracticeTab",
                    serde_json::json!({
                        "action": "tick",
                        "ms": pos_ms,
                        "playing": playing,
                        "durationMs": dur_ms,
                    }),
                );
            }
        }
    }

    /// Flushes remote image URLs queued during view building and decodes arrived image bytes.
    fn sync_remote_images(&mut self) -> bool {
        let mut changed = false;

        if !self.client.ext.incoming_remote_images.is_empty() {
            let incoming = std::mem::take(&mut self.client.ext.incoming_remote_images);

            for (url, bytes) in incoming {
                self.assets.insert_remote_image(&url, bytes);
                changed = true;
            }
        }

        let pending = self.assets.drain_pending_remote_urls();

        for url in pending {
            self.proto.http_get(&format!("img:{url}"), &url, "{}", true);
        }

        changed
    }

    pub fn sync_scale_guide_listen(&mut self) {
        let sg = &self.client.ext.scale_guide;
        let enabled = sg.listen_enabled && self.page == Page::Jam && self.jam_section == 2;
        let chroma = enabled && sg.mode == "chord";
        let want = (enabled, chroma);

        if (self.scale_guide_listen_sent.is_none() && !enabled) || self.scale_guide_listen_sent == Some(want) {
            return;
        }

        self.scale_guide_listen_sent = Some(want);
        self.proto
            .tuner_action("listen", serde_json::json!({ "enabled": enabled, "chroma": chroma }));
    }

    /// Whether the looper can be used: its feature is on and the app is the standalone one.
    pub fn looper_available(&self) -> bool {
        self.client.ext.feature_enabled("looper") && self.client.ext.looper.available
    }

    /// Open, and still allowed to be: switching the feature off takes the strip away with it.
    pub fn looper_strip_shown(&self) -> bool {
        self.looper_strip_open && self.looper_available()
    }

    pub fn toggle_looper_strip(&mut self) {
        self.looper_strip_open = !self.looper_strip_open && self.looper_available();

        if self.looper_strip_open {
            self.proto.send("getLooperState", serde_json::json!({}));
        }
    }

    /// The engine follows the feature flag (`looper.ts`), so a riff can be added before the strip
    /// has ever been opened. Sent once per change of mind, until the engine's state agrees.
    fn sync_looper_enabled(&mut self) {
        let l = &self.client.ext.looper;

        if !l.known || !l.available || self.client.ext.app_settings.is_empty() {
            return;
        }

        let on = self.client.ext.feature_enabled("looper");

        if l.enabled == on {
            self.looper_enabled_sent = None;
        } else if self.looper_enabled_sent != Some(on) {
            self.looper_enabled_sent = Some(on);
            self.proto.set_looper(serde_json::json!({ "enabled": on }));
        }
    }

    pub fn undo_chain(&mut self) {
        // A knob moved after this is a new step, however soon.
        self.client.chain_history.last_param_edit = None;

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
        // A knob moved after this is a new step, however soon.
        self.client.chain_history.last_param_edit = None;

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
            name: tr("app.blackAlbumFullRig").to_string(),
            category: "Metal".to_string(),
            source: "factory".to_string(),
            description: tr("app.highGainScoopedThrashTone").to_string(),
            tags: vec!["metal".to_string(), "high-gain".to_string()],
            ..Default::default()
        },
        PresetSummary {
            id: "demo-clean".to_string(),
            name: tr("app.warmStudioClean").to_string(),
            category: "Clean".to_string(),
            source: "factory".to_string(),
            description: tr("app.sparklingCleanWithRoomAmbience").to_string(),
            tags: vec!["clean".to_string()],
            ..Default::default()
        },
    ];
    let graph = SignalGraph {
        nodes: vec![
            GraphNode {
                id: INPUT_NODE_ID.to_string(),
                node_type: "input".to_string(),
                enabled: true,
                ..Default::default()
            },
            GraphNode {
                id: "gate1".to_string(),
                node_type: "noise-gate".to_string(),
                title: tr("common.noiseGate").to_string(),
                enabled: true,
                params: BTreeMap::from([("threshold".to_string(), -52.0), ("release".to_string(), 65.0)]),
                ..Default::default()
            },
            GraphNode {
                id: "amp1".to_string(),
                node_type: GUID_NAM_AMP.to_string(),
                title: tr("app.metalGuitarMixReady").to_string(),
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
                title: tr("app.parametricEq").to_string(),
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
            GraphNode {
                id: OUTPUT_NODE_ID.to_string(),
                node_type: "output".to_string(),
                enabled: true,
                ..Default::default()
            },
        ],
        edges: vec![
            GraphEdge {
                from: INPUT_NODE_ID.to_string(),
                to: "gate1".to_string(),
                from_port: 0,
                to_port: 0,
            },
            GraphEdge {
                from: "gate1".to_string(),
                to: "amp1".to_string(),
                from_port: 0,
                to_port: 0,
            },
            GraphEdge {
                from: "amp1".to_string(),
                to: "eq1".to_string(),
                from_port: 0,
                to_port: 0,
            },
            GraphEdge {
                from: "eq1".to_string(),
                to: OUTPUT_NODE_ID.to_string(),
                from_port: 0,
                to_port: 0,
            },
        ],
    };
    client.active_preset = Some(Preset {
        id: "demo-black-album".to_string(),
        name: tr("app.blackAlbumFullRig").to_string(),
        category: "Metal".to_string(),
        description: tr("app.demoPreset").to_string(),
        tags: Vec::new(),
        designed_peak_input_dbfs: None,
        graph: graph.clone(),
        scenes: vec![
            PresetScene {
                id: "rhythm".to_string(),
                title: tr("common.rhythm").to_string(),
                graph: graph.clone(),
            },
            PresetScene {
                id: "solo".to_string(),
                title: tr("common.solo").to_string(),
                graph,
            },
        ],
        active_scene_id: "solo".to_string(),
        raw: None,
    });
    client.catalog = vec![
        EffectTypeInfo {
            effect_type: GUID_NAM_AMP.to_string(),
            name: tr("app.neuralAmpNam").to_string(),
            category: "amp".to_string(),
            requires_resource: true,
            resource_type: "nam".to_string(),
            parameters: vec![
                EffectParamInfo {
                    key: "input".into(),
                    name: tr("common.input").into(),
                    unit: "dB".into(),
                    group: tr("common.level").into(),
                    min_value: -24.0,
                    max_value: 24.0,
                    default_value: 0.0,
                    ..Default::default()
                },
                EffectParamInfo {
                    key: "output".into(),
                    name: tr("common.output").into(),
                    unit: "dB".into(),
                    group: tr("common.level").into(),
                    min_value: -24.0,
                    max_value: 24.0,
                    default_value: 0.0,
                    ..Default::default()
                },
                EffectParamInfo {
                    key: "bass".into(),
                    name: tr("common.bass").into(),
                    unit: "dB".into(),
                    group: tr("common.tone").into(),
                    min_value: -12.0,
                    max_value: 12.0,
                    default_value: 0.0,
                    ..Default::default()
                },
                EffectParamInfo {
                    key: "mid".into(),
                    name: tr("app.mid").into(),
                    unit: "dB".into(),
                    group: tr("common.tone").into(),
                    min_value: -12.0,
                    max_value: 12.0,
                    default_value: 0.0,
                    ..Default::default()
                },
                EffectParamInfo {
                    key: "treble".into(),
                    name: tr("app.treble").into(),
                    unit: "dB".into(),
                    group: tr("common.tone").into(),
                    min_value: -12.0,
                    max_value: 12.0,
                    default_value: 0.0,
                    ..Default::default()
                },
                EffectParamInfo {
                    key: "presence".into(),
                    name: tr("app.presence").into(),
                    unit: "dB".into(),
                    group: tr("common.tone").into(),
                    min_value: -12.0,
                    max_value: 12.0,
                    default_value: 0.0,
                    ..Default::default()
                },
            ],
            ..Default::default()
        },
        EffectTypeInfo {
            effect_type: GUID_PARAMETRIC_EQ.to_string(),
            name: tr("app.parametricEq").to_string(),
            category: "eq".to_string(),
            parameters: vec![
                EffectParamInfo {
                    key: "lowFreq".into(),
                    name: tr("app.lowFreq").into(),
                    unit: "Hz".into(),
                    group: tr("common.low").into(),
                    min_value: 20.0,
                    max_value: 500.0,
                    default_value: 100.0,
                    log_taper: true,
                    ..Default::default()
                },
                EffectParamInfo {
                    key: "lowGain".into(),
                    name: tr("app.lowGain").into(),
                    unit: "dB".into(),
                    group: tr("common.low").into(),
                    min_value: -18.0,
                    max_value: 18.0,
                    default_value: 0.0,
                    ..Default::default()
                },
                EffectParamInfo {
                    key: "lowMidFreq".into(),
                    name: tr("app.lowMidFreq").into(),
                    unit: "Hz".into(),
                    group: tr("common.lowMid").into(),
                    min_value: 100.0,
                    max_value: 2000.0,
                    default_value: 400.0,
                    log_taper: true,
                    ..Default::default()
                },
                EffectParamInfo {
                    key: "lowMidGain".into(),
                    name: tr("app.lowMidGain").into(),
                    unit: "dB".into(),
                    group: tr("common.lowMid").into(),
                    min_value: -18.0,
                    max_value: 18.0,
                    default_value: 0.0,
                    ..Default::default()
                },
                EffectParamInfo {
                    key: "highMidFreq".into(),
                    name: tr("app.highMidFreq").into(),
                    unit: "Hz".into(),
                    group: tr("common.highMid").into(),
                    min_value: 500.0,
                    max_value: 8000.0,
                    default_value: 2000.0,
                    log_taper: true,
                    ..Default::default()
                },
                EffectParamInfo {
                    key: "highMidGain".into(),
                    name: tr("app.highMidGain").into(),
                    unit: "dB".into(),
                    group: tr("common.highMid").into(),
                    min_value: -18.0,
                    max_value: 18.0,
                    default_value: 0.0,
                    ..Default::default()
                },
                EffectParamInfo {
                    key: "highFreq".into(),
                    name: tr("app.highFreq").into(),
                    unit: "Hz".into(),
                    group: tr("common.high").into(),
                    min_value: 1500.0,
                    max_value: 18000.0,
                    default_value: 6000.0,
                    log_taper: true,
                    ..Default::default()
                },
                EffectParamInfo {
                    key: "highGain".into(),
                    name: tr("app.highGain").into(),
                    unit: "dB".into(),
                    group: tr("common.high").into(),
                    min_value: -18.0,
                    max_value: 18.0,
                    default_value: 0.0,
                    ..Default::default()
                },
            ],
            ..Default::default()
        },
        EffectTypeInfo {
            effect_type: "noise-gate".to_string(),
            name: tr("common.noiseGate").to_string(),
            category: "dynamics".to_string(),
            parameters: vec![
                EffectParamInfo {
                    key: "threshold".into(),
                    name: tr("app.threshold2").into(),
                    unit: "dB".into(),
                    group: tr("common.gate2").into(),
                    min_value: -90.0,
                    max_value: -10.0,
                    default_value: -60.0,
                    ..Default::default()
                },
                EffectParamInfo {
                    key: "release".into(),
                    name: tr("app.release").into(),
                    unit: "ms".into(),
                    group: tr("common.gate2").into(),
                    min_value: 5.0,
                    max_value: 500.0,
                    default_value: 60.0,
                    ..Default::default()
                },
            ],
            ..Default::default()
        },
    ];
}

/// The Rune UI's entry in the editors' saved view state (`uiViewState.rune`): its page and the
/// tab chosen on each page. Every field is optional on the way in, and tabs are clamped to the
/// ones that exist, so a view saved by another version restores what it can.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct SavedRuneView {
    page: Option<Page>,
    tones_tab: Option<usize>,
    jam_section: Option<usize>,
    jam_practice_tab: Option<usize>,
    settings_tab: Option<usize>,
}

impl SavedRuneView {
    fn to_json(self) -> serde_json::Value {
        serde_json::json!({
            "page": self.page.map(page_key),
            "tonesTab": self.tones_tab,
            "jamSection": self.jam_section,
            "jamPracticeTab": self.jam_practice_tab,
            "settingsTab": self.settings_tab,
        })
    }

    /// The `rune` entry of a whole view state, if it has one.
    fn from_view_state(view: &serde_json::Value) -> Option<Self> {
        let rune = view.get("rune").filter(|v| v.is_object())?;
        let tab = |k: &str, max: usize| rune.get(k).and_then(|v| v.as_u64()).map(|v| (v as usize).min(max));
        Some(Self {
            page: rune.get("page").and_then(|v| v.as_str()).and_then(page_from_key),
            tones_tab: tab("tonesTab", 3),
            jam_section: tab("jamSection", 4),
            jam_practice_tab: tab("jamPracticeTab", 3),
            settings_tab: tab("settingsTab", 5),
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

#[cfg(test)]
mod size_tests {
    use super::*;

    #[test]
    fn the_state_stays_small_enough_to_move_at_start_up() {
        // Rune's start-up holds about seven copies at once, on a 1 MB stack; 58 KB overflowed it.
        // Put large new fields in a `Box`.
        let size = std::mem::size_of::<AppState>();
        assert!(size <= 16 * 1024, "AppState is {size} bytes");
    }
}

#[cfg(test)]
mod saved_rune_view_tests {
    use super::*;

    #[test]
    fn round_trips_through_the_view_state() {
        let view = SavedRuneView {
            page: Some(Page::Jam),
            tones_tab: Some(2),
            jam_section: Some(2),
            jam_practice_tab: Some(1),
            settings_tab: Some(4),
        };
        // As the engine stores it: the web UI's own keys beside the Rune entry.
        let state = serde_json::json!({ "mainPanel": "play", "rune": view.to_json() });
        assert_eq!(SavedRuneView::from_view_state(&state), Some(view));
    }

    #[test]
    fn restores_what_it_can_from_another_version() {
        let state = serde_json::json!({ "rune": { "page": "nowhere", "tonesTab": 99, "jamSection": "x" } });
        let saved = SavedRuneView::from_view_state(&state).unwrap();
        assert_eq!(saved.page, None, "an unknown page is ignored");
        assert_eq!(saved.tones_tab, Some(3), "a tab past the last is clamped");
        assert_eq!(saved.jam_section, None);
        assert_eq!(
            SavedRuneView::from_view_state(&serde_json::json!({ "native": {} })),
            None
        );
        // Settings is never restored as the page: the page behind it is saved instead.
        assert_eq!(page_from_key("settings"), None);
    }

    #[test]
    fn transition_animations_off_by_default_and_chooser_stays_open_on_load() {
        let mut s = AppState::for_tests();
        assert!(!s.transition_animations(), "off unless switched on");
        s.client.ext.app_settings.insert(
            app_config::UI_TRANSITION_ANIMATIONS.to_string(),
            serde_json::json!(true),
        );
        assert!(s.transition_animations());

        s.preset_chooser_open = true;
        s.client.active_preset_id = "preset-a".to_string();
        s.request_preset_action(PendingPresetAction::LoadPreset("preset-b".to_string()));
        assert!(s.preset_chooser_open, "chooser stays open while auditioning presets");
        assert_eq!(s.client.loading_preset_id, "preset-b");
    }

    #[test]
    fn dropdown_keyboard_nav_skips_headers_and_disabled() {
        let items = vec![
            DropdownItem::header("Group A"),
            DropdownItem::new("Alpha", false),
            DropdownItem::new("Beta", false).disabled(true),
            DropdownItem::header("Group B"),
            DropdownItem::new("Gamma", true),
            DropdownItem::new("Delta", false),
        ];
        let mut dd = DropdownMenu {
            key: "test".to_string(),
            anchor: [0.0; 4],
            highlighted: DropdownMenu::initial_highlight(&items),
            items,
            on_pick: std::rc::Rc::new(|_, _| {}),
        };
        assert_eq!(dd.highlighted, Some(4));
        dd.move_highlight(1);
        assert_eq!(dd.highlighted, Some(5));
        dd.move_highlight(1);
        assert_eq!(dd.highlighted, Some(1));
        dd.move_highlight(1);
        assert_eq!(dd.highlighted, Some(4));
        dd.jump_first();
        assert_eq!(dd.highlighted, Some(1));
        dd.jump_last();
        assert_eq!(dd.highlighted, Some(5));
        assert!(dd.jump_typeahead('g'));
        assert_eq!(dd.highlighted, Some(4));
        assert!(!dd.jump_typeahead('b'));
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

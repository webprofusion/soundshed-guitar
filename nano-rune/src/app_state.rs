#![allow(dead_code)]

use crate::assets::{Assets, resolve_ui_asset_root};
use crate::bridge::{EmbeddedHostLink, EngineBridge, EngineTransport};
use crate::model::*;
use crate::protocol::ProtocolClient;
use crate::theme::Theme;
use rune::TextEdit;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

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
    pub save_preset_folder_id: String,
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
    pub tones_lib_page: usize,
    pub tones_lib_selected: std::collections::HashSet<String>,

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

    // Drag-to-reorder state on signal chain
    pub dragging_node_id: Option<String>,
    pub drag_hover_target: Option<String>,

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
            proto.request_effect_response(&selected_node_id);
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
            save_preset_folder_id: String::new(),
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
            tones_lib_page: 0,
            tones_lib_selected: std::collections::HashSet::new(),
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

    pub fn close_all_popovers(&mut self) {
        let was_midi = self.midi_modal_open;
        let was_tuner = self.tuner_modal_open;
        self.preset_chooser_open = false;
        self.new_preset_menu_open = false;
        self.preset_extra_menu_open = false;
        self.save_preset_modal_open = false;
        self.confirm_delete_preset_id = None;
        self.confirm_delete_scene_id = None;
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
            self.proto.tuner_action("stop", serde_json::json!({}));
        }
        self.jam_riff_capture_open = false;
        self.effect_presets_menu_open = false;
        self.effect_picker = None;
        self.resource_picker = None;
        self.context_menu = None;
        self.enum_menu = None;
        self.midi_learn_menu = None;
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
                self.proto.watch_spectrum("preset", &node.id);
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

    pub fn poll_engine(&mut self) -> bool {
        let changed = self.proto.drain(&mut self.client);
        if changed {
            self.ensure_valid_selection();
            self.request_response_if_needed();
            // Auto-apply Gate Learn threshold when engine reports "done"
            let gl = &self.client.ext.gate_learn;
            if gl.state == "done" {
                let sig = format!("{}:{}:{:.2}:{}", gl.scope, gl.node_id, gl.threshold_db, gl.bands_threshold_db.len());
                if sig != self.gate_learn_applied_sig {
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
            }
        }
        // Renew 5-second engine leases every 2 seconds while relevant panels are visible
        if self.lease_last_renew.elapsed() >= std::time::Duration::from_millis(2000) {
            self.lease_last_renew = Instant::now();
            if self.global_eq_open {
                self.proto.watch_spectrum("post", "global_eq");
            } else if matches!(self.page, Page::Chain | Page::Effect) && !self.selected_node_id.is_empty() {
                self.proto.watch_spectrum("preset", &self.selected_node_id);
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
        changed
    }

    pub fn undo_chain(&mut self) {
        if let Some(prev) = self.client.chain_history.undo_stack.pop() {
            if let Some(p) = &mut self.client.active_preset {
                self.client.chain_history.redo_stack.push(p.graph.clone());
                p.graph = prev;
                self.ensure_valid_selection();
                self.proto.sync_graph_to_engine(&self.client);
            }
        }
    }

    pub fn redo_chain(&mut self) {
        if let Some(next) = self.client.chain_history.redo_stack.pop() {
            if let Some(p) = &mut self.client.active_preset {
                self.client.chain_history.undo_stack.push(p.graph.clone());
                p.graph = next;
                self.ensure_valid_selection();
                self.proto.sync_graph_to_engine(&self.client);
            }
        }
    }

    pub fn toggle_ab(&mut self) {
        if let Some(p) = &mut self.client.active_preset {
            if self.client.chain_history.active_slot_b {
                self.client.chain_history.slot_b = Some(p.graph.clone());
                if let Some(a) = self.client.chain_history.slot_a.clone() {
                    p.graph = a;
                }
                self.client.chain_history.active_slot_b = false;
            } else {
                self.client.chain_history.slot_a = Some(p.graph.clone());
                if let Some(b) = self.client.chain_history.slot_b.clone() {
                    p.graph = b;
                } else {
                    self.client.chain_history.slot_b = Some(p.graph.clone());
                }
                self.client.chain_history.active_slot_b = true;
            }
            self.ensure_valid_selection();
            self.proto.sync_graph_to_engine(&self.client);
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

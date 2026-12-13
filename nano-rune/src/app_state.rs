#![allow(dead_code)]

use crate::assets::{Assets, resolve_ui_asset_root};
use crate::bridge::EngineBridge;
use crate::model::*;
use crate::protocol::ProtocolClient;
use crate::theme::Theme;
use rune::TextEdit;
use std::collections::BTreeMap;
use std::sync::Arc;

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
    pub preset_search: TextEdit,
    pub preset_filter: PresetFilter,
    pub theme_flyout_open: bool,
    pub controls_sheet_open: bool,
    pub options_sheet_open: bool,
    pub global_eq_open: bool,
    pub effect_presets_menu_open: bool,
    pub effect_picker: Option<PickerTarget>,
    pub picker_category: String,
    pub picker_search: TextEdit,
    pub resource_picker: Option<ResourcePickerState>,
    pub resource_search: TextEdit,
    pub context_menu: Option<ContextMenuState>,
    pub enum_menu: Option<EnumMenuState>,

    // Drag-to-reorder state on signal chain
    pub dragging_node_id: Option<String>,
    pub drag_hover_target: Option<String>,

    // Last node for which we requested a frequency response
    pub last_response_node_id: String,
    pub last_response_sig: String,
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
            Ok(b) => Some(b),
            Err(e) => {
                eprintln!("[nano-rune] bridge unavailable ({e}); running with built-in demo state");
                None
            }
        };
        let has_bridge = bridge.is_some();
        let mut proto = ProtocolClient::new(bridge);
        let mut client = ClientState::default();

        if has_bridge {
            proto.start();
            // Pump briefly so initial state (presets, catalog, active preset) arrives before frame 1
            // (crucial for deterministic headless `--snap` rendering!).
            let start = std::time::Instant::now();
            while start.elapsed() < std::time::Duration::from_millis(1200) {
                proto.drain(&mut client);
                if client.have_state && client.active_preset.is_some() && !client.catalog.is_empty() {
                    // Drain any follow-up presetList/favorites messages that arrived in the same burst
                    std::thread::sleep(std::time::Duration::from_millis(40));
                    proto.drain(&mut client);
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        }

        if client.active_preset.is_none() {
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
            preset_search: TextEdit::new(""),
            preset_filter: PresetFilter::All,
            theme_flyout_open: false,
            controls_sheet_open: false,
            options_sheet_open: false,
            global_eq_open: false,
            effect_presets_menu_open: false,
            effect_picker: None,
            picker_category: "all".to_string(),
            picker_search: TextEdit::new(""),
            resource_picker: None,
            resource_search: TextEdit::new(""),
            context_menu: None,
            enum_menu: None,
            dragging_node_id: None,
            drag_hover_target: None,
            last_response_node_id: String::new(),
            last_response_sig: String::new(),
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
        self.preset_chooser_open = false;
        self.theme_flyout_open = false;
        self.controls_sheet_open = false;
        self.options_sheet_open = false;
        self.global_eq_open = false;
        self.effect_presets_menu_open = false;
        self.effect_picker = None;
        self.resource_picker = None;
        self.context_menu = None;
        self.enum_menu = None;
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
            self.proto.request_effect_response(&self.selected_node_id);
        }
    }

    pub fn poll_engine(&mut self) -> bool {
        let changed = self.proto.drain(&mut self.client);
        if changed {
            self.ensure_valid_selection();
            self.request_response_if_needed();
        }
        changed
    }

    pub fn undo_chain(&mut self) {
        if let Some(prev) = self.client.chain_history.undo_stack.pop() {
            if let Some(p) = &mut self.client.active_preset {
                self.client.chain_history.redo_stack.push(p.graph.clone());
                p.graph = prev;
                self.ensure_valid_selection();
            }
        }
    }

    pub fn redo_chain(&mut self) {
        if let Some(next) = self.client.chain_history.redo_stack.pop() {
            if let Some(p) = &mut self.client.active_preset {
                self.client.chain_history.undo_stack.push(p.graph.clone());
                p.graph = next;
                self.ensure_valid_selection();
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

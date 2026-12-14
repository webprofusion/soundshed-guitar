//! Language-neutral ViewModel snapshot (UiViewModel) consumed by all compiled .ssui.xml templates.
//!
//! Split by broad feature category (chrome, play, 	ones_setlist, jam_tools, settings)
//! while preserving exact field parity with the C++20 Nano Q runtime (cpp-proof/runtime/).

#![allow(dead_code, non_snake_case)]

mod chrome;
mod jam_tools;
mod play;
mod settings;
mod tones_setlist;

pub use chrome::*;
pub use jam_tools::*;
pub use play::*;
pub use settings::*;
pub use tones_setlist::*;

use crate::app_state::AppState;
use crate::model::{DensityMode, Page, is_mixer_type};
use crate::theme::{THEMES, Theme};

#[derive(Clone, Debug, Default)]
pub struct UiViewModel {
    pub locale: String,
    pub isWide: bool,
    pub isSplit: bool,
    pub viewportW: f64,
    pub viewportH: f64,
    pub activePage: String,
    pub playActive: bool,
    pub engineConnected: bool,
    pub updateVersion: String,
    pub themeId: String,
    pub themeLabel: String,
    pub zoomLabel: String,
    pub densityIndex: i64,
    pub showAppUiSwitch: bool,
    pub nativeEditorEnabled: bool,
    pub toastText: String,
    pub hasToast: bool,
    pub hasAnyOverlay: bool,
    pub toastBottomOffset: f64,
    pub learnHudMessage: String,
    pub hasLearnHud: bool,
    pub hasAudition: bool,
    pub auditionNode: String,
    pub auditionName: String,
    pub features: FeaturesVm,
    pub overlays: OverlaysVm,
    pub confirm: ConfirmVm,
    pub commandPalette: Vec<CommandItemVm>,
    pub controlBar: ControlBarVm,
    pub footer: FooterVm,
    pub presetChooser: PresetChooserVm,
    pub chain: ChainVm,
    pub effect: EffectVm,
    pub tones: TonesVm,
    pub jam: JamVm,
    pub setlist: SetlistVm,
    pub settings: SettingsVm,
    pub tuner: TunerVm,
    pub metronome: MetronomeVm,
    pub midi: MidiVm,
    pub looper: LooperVm,
    pub designers: DesignersVm,
    pub themes: Vec<ThemeTileVm>,
}

#[derive(Clone, Debug, Default)]
pub struct FeaturesVm {
    pub jam: bool,
    pub looper: bool,
    pub riffLibrary: bool,
    pub factoryPacks: bool,
    pub debugSnap: bool,
    pub effectsPads: bool,
    pub toneSharing: bool,
    pub tone3000: bool,
    pub pickupMatch: bool,
    pub effectLayouts: bool,
}

#[derive(Clone, Debug, Default)]
pub struct OverlaysVm {
    pub presetChooser: bool,
    pub newPresetMenu: bool,
    pub presetExtraMenu: bool,
    pub savePresetModal: bool,
    pub presetDetails: bool,
    pub inputModeFlyout: bool,
    pub otherInputHint: bool,
    pub inputLevellingFlyout: bool,
    pub inputLevellingModal: bool,
    pub gateSettingsFlyout: bool,
    pub outputStatusFlyout: bool,
    pub bpmPopover: bool,
    pub demoClipMenu: bool,
    pub themeFlyout: bool,
    pub controlsSheet: bool,
    pub optionsSheet: bool,
    pub globalEq: bool,
    pub tunerModal: bool,
    pub metronomeModal: bool,
    pub midiModal: bool,
    pub riffCapture: bool,
    pub riffEdit: bool,
    pub effectPicker: bool,
    pub resourcePicker: bool,
    pub effectPresets: bool,
    pub contextMenu: bool,
    pub midiLearnMenu: bool,
    pub layoutPicker: bool,
    pub unsavedChanges: bool,
    pub updateModal: bool,
    pub tsAuthModal: bool,
    pub tsPublishModal: bool,
    pub practiceEqModal: bool,
    pub blendEditor: bool,
    pub compositeEditor: bool,
    pub layoutDesigner: bool,
    pub wasmDesigner: bool,
    pub commandPalette: bool,
    pub confirmModal: bool,
    pub scaleSetup: bool,
    pub dropdown: bool,
}

#[derive(Clone, Debug, Default)]
pub struct ConfirmVm {
    pub title: String,
    pub message: String,
    pub confirmLabel: String,
}

#[derive(Clone, Debug, Default)]
pub struct CommandItemVm {
    pub key: String,
    pub badge: String,
    pub label: String,
    pub hint: String,
    pub actionId: String,
    pub actionArg: String,
}

#[derive(Clone, Debug, Default)]
pub struct ThemeTileVm {
    pub id: String,
    pub label: String,
    pub active: bool,
}


#[derive(Clone, Debug, Default)]
pub struct SimpleItemVm {
    pub id: String,
    pub name: String,
    pub detail: String,
    pub active: bool,
    pub badge: String,
}

#[derive(Clone, Debug, Default)]
pub struct ModeOptionVm {
    pub id: String,
    pub icon: String,
    pub label: String,
    pub description: String,
    pub active: bool,
}


impl UiViewModel {
    pub fn from_state(s: &AppState, theme: &Theme) -> Self {
        let wide = s.is_wide();
        let split = s.is_split();
        let active_page = match s.page {
            Page::Chain => "chain",
            Page::Effect => "effect",
            Page::Tones => "tones",
            Page::Jam => "jam",
            Page::Setlist => "setlist",
            Page::Settings => "settings",
        }
        .to_string();
        let play_active = matches!(s.page, Page::Chain | Page::Effect | Page::Setlist);

        let locale = s
            .client
            .ext
            .app_settings
            .get("ui.locale")
            .and_then(|v| v.as_str())
            .unwrap_or("en")
            .to_string();

        let learn_msg = if !s.client.ext.automation.midi_learn_slot_id.is_empty() {
            let sid = &s.client.ext.automation.midi_learn_slot_id;
            let lbl = s
                .client
                .ext
                .automation
                .slots
                .iter()
                .find(|sl| sl.slot_id == *sid)
                .map(|sl| sl.label.as_str())
                .unwrap_or("Control");
            format!("Move a MIDI control to map {lbl}…")
        } else if !s.client.ext.automation.key_learn_slot_id.is_empty() {
            let sid = &s.client.ext.automation.key_learn_slot_id;
            let lbl = s
                .client
                .ext
                .automation
                .slots
                .iter()
                .find(|sl| sl.slot_id == *sid)
                .map(|sl| sl.label.as_str())
                .unwrap_or("Control");
            format!("Press a key to map {lbl}…")
        } else {
            String::new()
        };

        let themes = THEMES
            .iter()
            .map(|t| ThemeTileVm {
                id: t.id.to_string(),
                label: t.label.to_string(),
                active: s.client.theme == t.id,
            })
            .collect();

        let zooms: [(&str, f32); 8] = [
            ("75%", 0.75),
            ("90%", 0.90),
            ("100%", 1.0),
            ("110%", 1.10),
            ("125%", 1.25),
            ("150%", 1.50),
            ("175%", 1.75),
            ("200%", 2.0),
        ];
        let zoom_label = zooms
            .iter()
            .find(|(_, z)| (s.client.zoom - z).abs() < 0.02)
            .map(|(l, _)| (*l).to_string())
            .unwrap_or_else(|| format!("{:.0}%", s.client.zoom * 100.0));

        let density_index = match s.client.density {
            DensityMode::Auto => 0,
            DensityMode::Full => 1,
            DensityMode::Compact => 2,
        };

        Self {
            locale: locale.clone(),
            isWide: wide,
            isSplit: split,
            viewportW: s.viewport[0] as f64,
            viewportH: s.viewport[1] as f64,
            activePage: active_page,
            playActive: play_active,
            engineConnected: s.proto.bridge.is_some(),
            updateVersion: s.client.ext.app_info.update_available_version.clone(),
            themeId: theme.id().to_string(),
            themeLabel: theme.label().to_string(),
            zoomLabel: zoom_label,
            densityIndex: density_index,
            showAppUiSwitch: s.client.ext.environment.native_editor
                && !s.client.ext.environment.native_editor_only,
            nativeEditorEnabled: s.client.ext.setting_bool("ui.nativeEditor", true),
            toastText: s.client.toast.clone().unwrap_or_default(),
            hasToast: s.client.toast.is_some(),
            hasAnyOverlay: s.preset_chooser_open
                || s.new_preset_menu_open
                || s.preset_extra_menu_open
                || s.save_preset_modal_open
                || s.preset_details_id.is_some()
                || s.input_mode_flyout_open
                || s.client.ext.other_input_hint.suggested_mode.is_some()
                || s.input_levelling_flyout_open
                || s.input_levelling_modal_open
                || s.gate_settings_flyout_open
                || s.output_status_flyout_open
                || s.bpm_popover_open
                || s.demo_clip_menu_open
                || s.theme_flyout_open
                || s.controls_sheet_open
                || s.options_sheet_open
                || s.global_eq_open
                || s.tuner_modal_open
                || s.metronome_modal_open
                || s.midi_modal_open
                || s.jam_riff_capture_open
                || s.jam_riff_edit_id.is_some()
                || (s.effect_picker.is_some() && !split)
                || s.resource_picker.is_some()
                || s.effect_presets_menu_open
                || s.context_menu.is_some()
                || s.midi_learn_menu.is_some()
                || s.layout_picker_open
                || s.pending_preset_action.is_some()
                || s.update_modal_open
                || s.ts_auth_modal_open
                || s.ts_publish_modal_open
                || s.practice_eq_modal_open
                || s.blend_editor_open
                || s.composite_editor_open
                || s.layout_designer_open
                || s.wasm_designer_open
                || s.command_palette_open
                || s.confirm_modal.is_some()
                || s.sg_setup_open
                || s.dropdown.is_some(),
            toastBottomOffset: if s.looper_strip_open {
                if s.looper_layers_open { 240.0 } else { 118.0 }
            } else {
                72.0
            },
            hasLearnHud: !learn_msg.is_empty(),
            learnHudMessage: learn_msg,
            hasAudition: s.audition.is_some(),
            auditionNode: s.audition.as_ref().map(|a| a.node_label.clone()).unwrap_or_default(),
            auditionName: s.audition.as_ref().map(|a| a.current_name.clone()).unwrap_or_default(),
            features: FeaturesVm {
                jam: s.client.ext.is_jam_experience_enabled(),
                looper: s.client.ext.feature_enabled("looper") && s.client.ext.looper.available,
                riffLibrary: s.client.ext.feature_enabled("riffLibrary"),
                factoryPacks: s.client.ext.feature_enabled("factoryPresetPacks"),
                debugSnap: s.client.ext.feature_enabled("debugStateCapture"),
                effectsPads: s.client.ext.feature_enabled("effectsPerformancePads"),
                toneSharing: s.client.ext.feature_enabled("toneSharing"),
                tone3000: s.client.ext.feature_enabled("tone3000"),
                pickupMatch: s.client.ext.feature_enabled("pickupMatch"),
                effectLayouts: s.client.ext.feature_enabled("effectLayouts"),
            },
            overlays: OverlaysVm {
                presetChooser: s.preset_chooser_open,
                newPresetMenu: s.new_preset_menu_open,
                presetExtraMenu: s.preset_extra_menu_open,
                savePresetModal: s.save_preset_modal_open,
                presetDetails: s.preset_details_id.is_some(),
                inputModeFlyout: s.input_mode_flyout_open,
                otherInputHint: !s.input_mode_flyout_open
                    && s.client.ext.other_input_hint.suggested_mode.is_some(),
                inputLevellingFlyout: s.input_levelling_flyout_open,
                inputLevellingModal: s.input_levelling_modal_open,
                gateSettingsFlyout: s.gate_settings_flyout_open,
                outputStatusFlyout: s.output_status_flyout_open,
                bpmPopover: s.bpm_popover_open,
                demoClipMenu: s.demo_clip_menu_open,
                themeFlyout: s.theme_flyout_open,
                controlsSheet: s.controls_sheet_open,
                optionsSheet: s.options_sheet_open,
                globalEq: s.global_eq_open,
                tunerModal: s.tuner_modal_open,
                metronomeModal: s.metronome_modal_open,
                midiModal: s.midi_modal_open,
                riffCapture: s.jam_riff_capture_open,
                riffEdit: s.jam_riff_edit_id.is_some(),
                effectPicker: s.effect_picker.is_some(),
                resourcePicker: s.resource_picker.is_some(),
                effectPresets: s.effect_presets_menu_open,
                contextMenu: s.context_menu.is_some(),
                midiLearnMenu: s.midi_learn_menu.is_some(),
                layoutPicker: s.layout_picker_open,
                unsavedChanges: s.pending_preset_action.is_some(),
                updateModal: s.update_modal_open,
                tsAuthModal: s.ts_auth_modal_open,
                tsPublishModal: s.ts_publish_modal_open,
                practiceEqModal: s.practice_eq_modal_open,
                blendEditor: s.blend_editor_open,
                compositeEditor: s.composite_editor_open,
                layoutDesigner: s.layout_designer_open,
                wasmDesigner: s.wasm_designer_open,
                commandPalette: s.command_palette_open,
                confirmModal: s.confirm_modal.is_some(),
                scaleSetup: s.sg_setup_open,
                dropdown: s.dropdown.is_some(),
            },
            confirm: s
                .confirm_modal
                .as_ref()
                .map(|cm| ConfirmVm {
                    title: cm.title.clone(),
                    message: cm.message.clone(),
                    confirmLabel: cm.confirm_label.clone(),
                })
                .unwrap_or_default(),
            commandPalette: build_command_palette_vm(s),
            controlBar: build_control_bar_vm(s),
            footer: build_footer_vm(s),
            presetChooser: build_preset_chooser_vm(s),
            chain: build_chain_vm(s),
            effect: build_effect_vm(s),
            tones: build_tones_vm(s),
            jam: build_jam_vm(s),
            setlist: build_setlist_vm(s),
            settings: build_settings_vm(s),
            tuner: build_tuner_vm(s, &locale),
            metronome: build_metronome_vm(s),
            midi: build_midi_vm(s),
            looper: build_looper_vm(s),
            designers: DesignersVm {
                blendName: s.blend_editor_name.text.clone(),
                compositeName: s.composite_editor_name.text.clone(),
                layoutName: s.layout_designer_name.text.clone(),
                layoutSnapGrid: s.layout_designer_snap_grid,
                wasmName: s.wasm_designer_name.text.clone(),
            },
            themes,
        }
    }
}

fn build_command_palette_vm(s: &AppState) -> Vec<CommandItemVm> {
    if !s.command_palette_open {
        return Vec::new();
    }
    let q = s.command_palette_query.text.trim().to_lowercase();
    let matches_q = |hay: &str| {
        q.is_empty() || q.split_whitespace().all(|tok| hay.to_lowercase().contains(tok))
    };
    let mut out = Vec::new();
    let builtins: &[(&str, &str, &str, &str, &str)] = &[
        ("TOOL", "Open Chromatic Tuner", "Tuner & Intonation", "OpenTuner", ""),
        ("TOOL", "Open Metronome", "BPM & Beat Grid", "OpenMetronome", ""),
        ("TOOL", "Toggle Looper Strip", "Multi-layer Looper", "ToggleLooper", ""),
        ("TOOL", "Open MIDI & Automation", "Mappings & Keyboard", "OpenMidi", ""),
        ("TOOL", "Open Global 4-Band EQ", "Post-chain EQ", "OpenGlobalEq", ""),
        ("PAGE", "Go to Play / Signal Chain", "Main rig", "Navigate", "chain"),
        ("PAGE", "Go to Tones", "Community, Presets, TONE3000, Library", "Navigate", "tones"),
        ("PAGE", "Go to Jam", "Scale Guide, Riffs, Practice Tool", "Navigate", "jam"),
        ("PAGE", "Go to Setlist / Performance Pads", "Stage view", "Navigate", "setlist"),
        ("PAGE", "Go to Settings", "Ctrl+,", "Navigate", "settings"),
    ];
    for (i, (badge, lbl, hint, act, arg)) in builtins.iter().enumerate() {
        if out.len() >= 24 {
            break;
        }
        if matches_q(&format!("{badge} {lbl} {hint}")) {
            out.push(CommandItemVm {
                key: format!("cmd/act/{i}"),
                badge: (*badge).into(),
                label: (*lbl).into(),
                hint: (*hint).into(),
                actionId: (*act).into(),
                actionArg: (*arg).into(),
            });
        }
    }
    for p in &s.client.preset_list {
        if out.len() >= 24 {
            break;
        }
        if matches_q(&format!("preset {} {} {}", p.name, p.category, p.tags.join(" "))) {
            out.push(CommandItemVm {
                key: format!("cmd/pre/{}", p.id),
                badge: "PRESET".into(),
                label: p.name.clone(),
                hint: p.category.clone(),
                actionId: "LoadPreset".into(),
                actionArg: p.id.clone(),
            });
        }
    }
    for eff in &s.client.catalog {
        if out.len() >= 24 {
            break;
        }
        if eff.catalog_hidden || is_mixer_type(&eff.effect_type) {
            continue;
        }
        if matches_q(&format!("add fx effect {} {}", eff.name, eff.category)) {
            out.push(CommandItemVm {
                key: format!("cmd/fx/{}", eff.effect_type),
                badge: "ADD FX".into(),
                label: eff.name.clone(),
                hint: eff.category.clone(),
                actionId: "AddEffectEnd".into(),
                actionArg: eff.effect_type.clone(),
            });
        }
    }
    for th in THEMES {
        if out.len() >= 24 {
            break;
        }
        if matches_q(&format!("theme {} {}", th.label, th.id)) {
            out.push(CommandItemVm {
                key: format!("cmd/th/{}", th.id),
                badge: "THEME".into(),
                label: format!("Switch Theme: {}", th.label),
                hint: if s.client.theme == th.id { "Active".into() } else { String::new() },
                actionId: "SelectTheme".into(),
                actionArg: th.id.into(),
            });
        }
    }
    out
}

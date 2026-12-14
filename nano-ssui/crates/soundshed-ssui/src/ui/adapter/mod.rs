//! Rust Rune runtime adapter for compiled .ssui.xml templates, split by feature category:
//! - ctions_chrome: Shell, Control Bar, Presets, Global EQ, Footer, Theme, Demo, Designers
//! - ctions_play: Signal Chain, Multi-Rig Mixer, FX Picker, Effect Panel, Custom Effects
//! - ctions_tones_jam: Tools (Tuner/Metro/MIDI/Looper), Tones, Jam, Setlist Pads, Settings
//! - controls: TextInput, Dropdown, Segmented, and f32/usize value dispatchers
//! - islands: Custom GPU/canvas island mounting

#![allow(dead_code)]

mod actions_chrome;
mod actions_play;
mod actions_tones_jam;
mod controls;
mod islands;

pub use crate::ui::viewmodel::UiViewModel;
pub use actions_chrome::open_save_modal;
pub use controls::{
    dispatch_action_f32, dispatch_action_usize, make_dropdown, make_segmented, make_text_input,
};
pub use islands::render_island;

use crate::app_state::AppState;
use crate::custom::widgets::ButtonLook;
use crate::theme::Theme;
use rune::{Color, Drag, Phase, Tx};

#[derive(Clone, Debug)]
pub enum ActionArg {
    Str(String),
    Int(i64),
    Float(f64),
    Bool(bool),
}

impl ActionArg {
    pub fn as_str(&self) -> &str {
        match self {
            Self::Str(s) => s.as_str(),
            _ => "",
        }
    }
    pub fn as_i64(&self) -> i64 {
        match self {
            Self::Int(n) => *n,
            Self::Float(f) => *f as i64,
            Self::Str(s) => s.parse().unwrap_or(0),
            Self::Bool(b) => i64::from(*b),
        }
    }
    pub fn as_f64(&self) -> f64 {
        match self {
            Self::Float(f) => *f,
            Self::Int(n) => *n as f64,
            Self::Str(s) => s.parse().unwrap_or(0.0),
            Self::Bool(b) => if *b { 1.0 } else { 0.0 },
        }
    }
}

pub trait ToActionArg {
    fn to_action_arg(&self) -> ActionArg;
}

impl ToActionArg for String {
    fn to_action_arg(&self) -> ActionArg {
        ActionArg::Str(self.clone())
    }
}
impl ToActionArg for &str {
    fn to_action_arg(&self) -> ActionArg {
        ActionArg::Str((*self).to_string())
    }
}
impl ToActionArg for &&str {
    fn to_action_arg(&self) -> ActionArg {
        ActionArg::Str((**self).to_string())
    }
}
impl ToActionArg for &String {
    fn to_action_arg(&self) -> ActionArg {
        ActionArg::Str((*self).clone())
    }
}
impl ToActionArg for i64 {
    fn to_action_arg(&self) -> ActionArg {
        ActionArg::Int(*self)
    }
}
impl ToActionArg for usize {
    fn to_action_arg(&self) -> ActionArg {
        ActionArg::Int(*self as i64)
    }
}
impl ToActionArg for f64 {
    fn to_action_arg(&self) -> ActionArg {
        ActionArg::Float(*self)
    }
}
impl ToActionArg for f32 {
    fn to_action_arg(&self) -> ActionArg {
        ActionArg::Float(*self as f64)
    }
}
impl ToActionArg for bool {
    fn to_action_arg(&self) -> ActionArg {
        ActionArg::Bool(*self)
    }
}

pub fn resolve_color_token(theme: &Theme, tok: &str) -> Color {
    match tok {
        "bg" | "bgPrimary" => theme.bg(),
        "bgSecondary" => theme.bar(),
        "bgTertiary" => theme.tertiary(),
        "bgSurface" => theme.surface(),
        "bgElevated" => theme.elevated(),
        "bgPanel" => theme.panel(),
        "bgCard" => theme.card(),
        "bgInput" => theme.input(),
        "bgHeader" => theme.header(),
        "bgFooter" => theme.footer(),
        "text" | "textPrimary" => theme.text(),
        "textSecondary" => theme.text_secondary(),
        "textTertiary" => theme.text_tertiary(),
        "textMuted" => theme.text_muted(),
        "textOnDark" => theme.text_on_dark(),
        "onAccent" => theme.on_accent(),
        "accent" => theme.accent(),
        "accentHover" => theme.accent_hover(),
        "accentDark" => theme.accent_dark(),
        "accentTint" => theme.accent_tint(),
        "success" => theme.success(),
        "info" => theme.info_col(),
        "error" => theme.error(),
        "warning" => theme.warning(),
        "border" | "borderLight" => theme.border(),
        "borderMedium" => theme.border_medium(),
        "borderStrong" => theme.border_strong(),
        "modalBg" => theme.modal_bg(),
        "modalBgRaised" => theme.modal_bg_raised(),
        "modalBorder" => theme.modal_border(),
        "modalText" => theme.modal_text(),
        "modalTextSecondary" => theme.modal_text_secondary(),
        "modalTextMuted" => theme.modal_text_muted(),
        "transparent" => Color::TRANSPARENT,
        _ => theme.text(),
    }
}

pub fn resolve_look_token(tok: &str) -> ButtonLook {
    match tok {
        "Plain" => ButtonLook::Plain,
        "Soft" => ButtonLook::Soft,
        "Edged" => ButtonLook::Edged,
        "Accent" => ButtonLook::Accent,
        "Primary" => ButtonLook::Primary,
        "Active" => ButtonLook::Active,
        "Unsaved" => ButtonLook::Unsaved,
        _ => ButtonLook::Tool,
    }
}

pub fn dispatch_drag(s: &mut AppState, name: &str, drag: &mut Drag, _tx: &mut Tx) {
    if name == "DragPlaySplit" {
        match drag.phase {
            Phase::Down => {
                if drag.clicks >= 2 {
                    s.chain_icons_mode = !s.chain_icons_mode;
                }
                drag.data = s.chain_area_height;
            }
            Phase::Move => {
                let wanted = (drag.data + drag.dy).clamp(64.0, 420.0);
                s.chain_icons_mode = wanted < 104.0;
                if !s.chain_icons_mode {
                    s.chain_area_height = wanted;
                }
            }
            Phase::Up => {}
        }
    }
}


pub fn dispatch_action(s: &mut AppState, name: &str, args: &[ActionArg]) {
    let a0_str = args.first().map(|a| a.as_str()).unwrap_or("");
    let a0_i64 = args.first().map(|a| a.as_i64()).unwrap_or(0);
    let a1_str = args.get(1).map(|a| a.as_str()).unwrap_or("");

    if actions_chrome::try_dispatch(s, name, a0_str, a0_i64, a1_str) {
        return;
    }
    if actions_play::try_dispatch(s, name, a0_str, a0_i64, a1_str) {
        return;
    }
    let _ = actions_tones_jam::try_dispatch(s, name, a0_str, a0_i64, a1_str);
}
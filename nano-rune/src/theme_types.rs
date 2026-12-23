//! Theme palette and control skin data types shared between `theme.rs` and the generated
//! `theme_tokens.generated.rs` / `theme_controls.generated.rs` tables.

#![allow(dead_code)]

#[derive(Clone, Copy, Debug)]
pub struct ThemeTokens {
    pub accent: u32,
    pub accent_hover: u32,
    pub accent_dark: u32,
    pub success: u32,
    pub info: u32,
    pub error: u32,
    pub warning: u32,
    pub bg_primary: u32,
    pub bg_secondary: u32,
    pub bg_tertiary: u32,
    pub bg_surface: u32,
    pub bg_elevated: u32,
    pub bg_panel: u32,
    pub bg_card: u32,
    pub bg_input: u32,
    pub bg_header: u32,
    pub bg_footer: u32,
    pub text_primary: u32,
    pub text_secondary: u32,
    pub text_tertiary: u32,
    pub text_muted: u32,
    pub text_on_dark: u32,
    pub text_on_dark_secondary: u32,
    pub border_light: u32,
    pub border_medium: u32,
    pub border_strong: u32,
    pub control_bg: u32,
    pub control_knob_bg: u32,
    pub control_border: u32,
    pub control_indicator: u32,
    pub knob_ring_start: u32,
    pub knob_ring_end: u32,
    pub knob_ring_track: u32,
    pub toggle_bg: u32,
    pub eq_curve_grid: u32,
    pub eq_curve_response: u32,
    pub eq_curve_handle_stroke: u32,
    pub eq_curve_spectrum_fill_top: u32,
    pub eq_curve_spectrum_fill_bottom: u32,
    pub eq_curve_spectrum_line: u32,
    pub eq_curve_tooltip_bg: u32,
    pub eq_curve_tooltip_text: u32,
    pub overlay_light: u32,
    pub modal_bg: u32,
    pub modal_bg_raised: u32,
    pub modal_border: u32,
    pub modal_border_medium: u32,
    pub modal_text: u32,
    pub modal_text_secondary: u32,
    pub modal_text_muted: u32,
    pub window_border: u32,
    pub button_bg: u32,
    pub button_border: u32,
    pub effect_shell_title_ink: u32,
    pub effect_shell_value_ink: u32,
    pub preset_favorite: u32,
    pub preset_unsaved_ink: u32,
    pub preset_unsaved_border: u32,
    pub sg_surface: u32,
    pub sg_fret: u32,
    pub sg_nut: u32,
    pub sg_capo: u32,
    pub sg_open_slot: u32,
    pub sg_dot_fill: u32,
    pub sg_dot_edge: u32,
    pub sg_dot_text: u32,
    pub sg_dim_fill: u32,
    pub sg_dim_text: u32,
    pub sg_box_line: u32,
    pub sg_box_dot: u32,
    pub sg_box_text: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct ThemeInfo {
    pub id: &'static str,
    pub label: &'static str,
    pub dark: bool,
    pub tokens: &'static ThemeTokens,
    pub ui_font: &'static str,
    pub title_font: &'static str,
}

#[derive(Clone, Copy, Debug)]
pub struct ControlBox {
    pub fill_top: u32,
    pub fill_bottom: u32,
    pub border: f32,
    pub border_colour: u32,
    pub radius: f32,
    pub ring: f32,
    pub ring_colour: u32,
    pub drop_colour: u32,
    pub drop_y: f32,
    pub drop_blur: f32,
    pub highlight: u32,
    pub shade: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct ControlText {
    pub colour: u32,
    pub size: f32,
    pub weight: i32,
    pub tracking: f32,
    pub upper: bool,
    pub family: &'static str,
}

#[derive(Clone, Copy, Debug)]
pub struct KnobPointer {
    pub top: f32,
    pub width: f32,
    pub height: f32,
    pub radius: f32,
    pub colour: u32,
    pub colour_below: u32,
    pub split: f32,
    pub glow: u32,
    pub glow_blur: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct KnobTick {
    pub colour: u32,
    pub width: f32,
    pub height: f32,
    pub bottom: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct KnobSkin {
    pub size: f32,
    pub inset: f32,
    pub face: ControlBox,
    pub image: &'static str,
    pub radial_x: f32,
    pub radial_y: f32,
    pub radial_inner: u32,
    pub radial_outer: u32,
    pub radial_end: f32,
    pub pointer: KnobPointer,
    pub tick: KnobTick,
}

#[derive(Clone, Copy, Debug)]
pub struct SwitchSkin {
    pub width: f32,
    pub height: f32,
    pub slot: ControlBox,
    pub thumb: ControlBox,
    pub thumb_size: f32,
    pub thumb_inset: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct TabSkin {
    pub text: ControlText,
    pub active: ControlText,
    pub line: u32,
    pub line_width: f32,
    pub rule: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct BackdropStop {
    pub colour: u32,
    pub at: f32,
    pub px: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct BackdropLayer {
    pub kind: i32,
    pub image: &'static str,
    pub place_x: f32,
    pub offset_x: f32,
    pub place_y: f32,
    pub offset_y: f32,
    pub size_mode: i32,
    pub width: f32,
    pub width_unit: i32,
    pub height: f32,
    pub height_unit: i32,
    pub repeat_x: bool,
    pub repeat_y: bool,
    pub angle: f32,
    pub repeating: bool,
    pub stop_count: usize,
    pub stops: [BackdropStop; 4],
}

#[derive(Clone, Copy, Debug)]
pub struct Backdrop {
    pub colour: u32,
    pub layers: &'static [BackdropLayer],
}

#[derive(Clone, Copy, Debug)]
pub struct Backdrops {
    pub header: Backdrop,
    pub control_bar: Backdrop,
    pub chain: Backdrop,
    pub main: Backdrop,
    pub stage: Backdrop,
    pub footer: Backdrop,
    pub shell: Backdrop,
    pub modal: Backdrop,
    pub modal_header: Backdrop,
    pub cheek_left: Backdrop,
    pub cheek_right: Backdrop,
    pub key_plain: Backdrop,
    pub key_on: Backdrop,
    pub key_primary: Backdrop,
    pub key_tool: Backdrop,
    pub key_nav: Backdrop,
    pub node_plain: Backdrop,
    pub node_selected: Backdrop,
    pub preset_display: Backdrop,
    pub tempo: Backdrop,
}

#[derive(Clone, Copy, Debug)]
pub struct KeySkin {
    pub drawn: bool,
    pub box_: ControlBox,
    pub wall: f32,
    pub wall_top: u32,
    pub wall_bottom: u32,
    pub wall_edge: f32,
    pub wall_edge_colour: u32,
    pub press: f32,
    pub ink: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct KeySkins {
    pub plain: KeySkin,
    pub on: KeySkin,
    pub primary: KeySkin,
    pub tool: KeySkin,
    pub nav: KeySkin,
}

#[derive(Clone, Copy, Debug)]
pub struct NodeSkin {
    pub face: KeySkin,
    pub name: ControlText,
    pub detail: u32,
    pub icon: ControlBox,
    pub fixed_border: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct NodeSkins {
    pub plain: NodeSkin,
    pub selected: NodeSkin,
}

#[derive(Clone, Copy, Debug)]
pub struct DisplaySkin {
    pub face: KeySkin,
    pub text: ControlText,
    pub glow: u32,
    pub glow_x: f32,
    pub glow_y: f32,
    pub glow_blur: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct ControlSkin {
    pub id: &'static str,
    pub knob: KnobSkin,
    pub label: ControlText,
    pub value: ControlText,
    pub switch_off: SwitchSkin,
    pub switch_on: SwitchSkin,
    pub tabs: TabSkin,
    pub group: ControlBox,
    pub group_title: ControlText,
    pub shell: ControlBox,
    pub section: ControlBox,
    pub art: ControlBox,
    pub card: ControlBox,
    pub card_padding: f32,
    pub card_title: ControlText,
    pub card_range: ControlText,
    pub plot: ControlBox,
    pub body: ControlText,
    pub title: ControlText,
    pub title_scale: f32,
    pub cheek_width: f32,
    pub cheek_radius: f32,
    pub gauge_face: &'static str,
    pub gauge_width: f32,
    pub gauge_height: f32,
    pub keys: KeySkins,
    pub nodes: NodeSkins,
    pub preset_display: DisplaySkin,
    pub tempo: DisplaySkin,
    pub backdrops: Backdrops,
}

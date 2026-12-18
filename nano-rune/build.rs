use std::env;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone)]
enum Val {
    Int(u64),
    Float(f64),
    Bool(bool),
    Str(String),
    Ident(String),
    List(Vec<Val>),
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn new(s: &'a str) -> Self {
        Self {
            bytes: s.as_bytes(),
            pos: 0,
        }
    }

    fn skip_ws(&mut self) {
        loop {
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
                self.pos += 1;
            }

            if self.pos + 1 < self.bytes.len() && self.bytes[self.pos] == b'/' && self.bytes[self.pos + 1] == b'/' {
                self.pos += 2;

                while self.pos < self.bytes.len() && self.bytes[self.pos] != b'\n' {
                    self.pos += 1;
                }

                continue;
            }

            if self.pos + 1 < self.bytes.len() && self.bytes[self.pos] == b'/' && self.bytes[self.pos + 1] == b'*' {
                self.pos += 2;

                while self.pos + 1 < self.bytes.len()
                    && !(self.bytes[self.pos] == b'*' && self.bytes[self.pos + 1] == b'/')
                {
                    self.pos += 1;
                }

                self.pos = (self.pos + 2).min(self.bytes.len());
                continue;
            }

            break;
        }
    }

    fn parse_val(&mut self) -> Val {
        self.skip_ws();
        let b = self.bytes[self.pos];

        if b == b'{' {
            self.pos += 1;
            let mut items = Vec::new();

            loop {
                self.skip_ws();

                if self.pos >= self.bytes.len() {
                    break;
                }

                if self.bytes[self.pos] == b'}' {
                    self.pos += 1;
                    break;
                }

                items.push(self.parse_val());
                self.skip_ws();

                if self.pos < self.bytes.len() && self.bytes[self.pos] == b',' {
                    self.pos += 1;
                }
            }

            return Val::List(items);
        }

        if b == b'"' {
            self.pos += 1;
            let mut s = String::new();

            while self.pos < self.bytes.len() {
                let c = self.bytes[self.pos];
                self.pos += 1;

                if c == b'"' {
                    break;
                }

                if c == b'\\' && self.pos < self.bytes.len() {
                    let esc = self.bytes[self.pos];
                    self.pos += 1;

                    match esc {
                        b'n' => s.push('\n'),
                        b't' => s.push('\t'),
                        b'\\' => s.push('\\'),
                        b'"' => s.push('"'),
                        other => s.push(other as char),
                    }
                } else {
                    s.push(c as char);
                }
            }

            return Val::Str(s);
        }

        if b == b'&' {
            self.pos += 1;
            let ident = self.parse_ident_str();
            return Val::Ident(ident);
        }

        if b == b'-' || b.is_ascii_digit() {
            let start = self.pos;

            if self.bytes[self.pos] == b'-' {
                self.pos += 1;
            }

            if self.pos + 1 < self.bytes.len()
                && self.bytes[self.pos] == b'0'
                && (self.bytes[self.pos + 1] == b'x' || self.bytes[self.pos + 1] == b'X')
            {
                self.pos += 2;
                let hex_start = self.pos;

                while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_hexdigit() {
                    self.pos += 1;
                }

                let hex = std::str::from_utf8(&self.bytes[hex_start..self.pos]).unwrap();

                while self.pos < self.bytes.len()
                    && (self.bytes[self.pos] == b'u' || self.bytes[self.pos] == b'U' || self.bytes[self.pos] == b'l')
                {
                    self.pos += 1;
                }

                return Val::Int(u64::from_str_radix(hex, 16).unwrap());
            }

            let mut is_float = false;

            while self.pos < self.bytes.len()
                && (self.bytes[self.pos].is_ascii_digit()
                    || self.bytes[self.pos] == b'.'
                    || self.bytes[self.pos] == b'e'
                    || self.bytes[self.pos] == b'E'
                    || ((self.bytes[self.pos] == b'+' || self.bytes[self.pos] == b'-')
                        && self.pos > start
                        && (self.bytes[self.pos - 1] == b'e' || self.bytes[self.pos - 1] == b'E')))
            {
                if self.bytes[self.pos] == b'.' || self.bytes[self.pos] == b'e' || self.bytes[self.pos] == b'E' {
                    is_float = true;
                }

                self.pos += 1;
            }

            let num_str = std::str::from_utf8(&self.bytes[start..self.pos]).unwrap();

            if self.pos < self.bytes.len() && (self.bytes[self.pos] == b'f' || self.bytes[self.pos] == b'F') {
                is_float = true;
                self.pos += 1;
            }

            if is_float {
                return Val::Float(num_str.parse::<f64>().unwrap());
            }

            if num_str.starts_with('-') {
                return Val::Float(num_str.parse::<f64>().unwrap());
            }

            return Val::Int(num_str.parse::<u64>().unwrap());
        }

        let ident = self.parse_ident_str();

        match ident.as_str() {
            "true" => Val::Bool(true),
            "false" => Val::Bool(false),
            _ => Val::Ident(ident),
        }
    }

    fn parse_ident_str(&mut self) -> String {
        self.skip_ws();
        let start = self.pos;

        while self.pos < self.bytes.len()
            && (self.bytes[self.pos].is_ascii_alphanumeric() || self.bytes[self.pos] == b'_')
        {
            self.pos += 1;
        }

        std::str::from_utf8(&self.bytes[start..self.pos]).unwrap().to_string()
    }
}

fn as_u32(v: &Val) -> u32 {
    match v {
        Val::Int(x) => *x as u32,
        _ => panic!("expected u32, got {v:?}"),
    }
}
fn as_i32(v: &Val) -> i32 {
    match v {
        Val::Int(x) => *x as i32,
        Val::Float(x) => *x as i32,
        _ => panic!("expected i32, got {v:?}"),
    }
}
fn as_f32(v: &Val) -> f32 {
    match v {
        Val::Float(x) => *x as f32,
        Val::Int(x) => *x as f32,
        _ => panic!("expected f32, got {v:?}"),
    }
}
fn as_bool(v: &Val) -> bool {
    match v {
        Val::Bool(b) => *b,
        _ => panic!("expected bool, got {v:?}"),
    }
}
fn as_str(v: &Val) -> &str {
    match v {
        Val::Str(s) => s.as_str(),
        _ => panic!("expected str, got {v:?}"),
    }
}
fn as_ident(v: &Val) -> &str {
    match v {
        Val::Ident(s) => s.as_str(),
        _ => panic!("expected ident, got {v:?}"),
    }
}
fn as_list(v: &Val) -> &[Val] {
    match v {
        Val::List(l) => l.as_slice(),
        _ => panic!("expected list, got {v:?}"),
    }
}

fn fmt_f32(v: f32) -> String {
    if v.fract() == 0.0 {
        format!("{v:.1}")
    } else {
        format!("{v}")
    }
}

fn emit_control_box(v: &Val) -> String {
    let l = as_list(v);
    format!(
        "ControlBox {{ fill_top: 0x{:08X}, fill_bottom: 0x{:08X}, border: {}, border_colour: 0x{:08X}, radius: {}, ring: {}, ring_colour: 0x{:08X}, drop_colour: 0x{:08X}, drop_y: {}, drop_blur: {}, highlight: 0x{:08X}, shade: 0x{:08X} }}",
        as_u32(&l[0]),
        as_u32(&l[1]),
        fmt_f32(as_f32(&l[2])),
        as_u32(&l[3]),
        fmt_f32(as_f32(&l[4])),
        fmt_f32(as_f32(&l[5])),
        as_u32(&l[6]),
        as_u32(&l[7]),
        fmt_f32(as_f32(&l[8])),
        fmt_f32(as_f32(&l[9])),
        as_u32(&l[10]),
        as_u32(&l[11])
    )
}

fn emit_control_text(v: &Val) -> String {
    let l = as_list(v);
    format!(
        "ControlText {{ colour: 0x{:08X}, size: {}, weight: {}, tracking: {}, upper: {}, family: {:?} }}",
        as_u32(&l[0]),
        fmt_f32(as_f32(&l[1])),
        as_i32(&l[2]),
        fmt_f32(as_f32(&l[3])),
        as_bool(&l[4]),
        as_str(&l[5])
    )
}

fn emit_knob_pointer(v: &Val) -> String {
    let l = as_list(v);
    format!(
        "KnobPointer {{ top: {}, width: {}, height: {}, radius: {}, colour: 0x{:08X}, colour_below: 0x{:08X}, split: {}, glow: 0x{:08X}, glow_blur: {} }}",
        fmt_f32(as_f32(&l[0])),
        fmt_f32(as_f32(&l[1])),
        fmt_f32(as_f32(&l[2])),
        fmt_f32(as_f32(&l[3])),
        as_u32(&l[4]),
        as_u32(&l[5]),
        fmt_f32(as_f32(&l[6])),
        as_u32(&l[7]),
        fmt_f32(as_f32(&l[8]))
    )
}

fn emit_knob_tick(v: &Val) -> String {
    let l = as_list(v);
    format!(
        "KnobTick {{ colour: 0x{:08X}, width: {}, height: {}, bottom: {} }}",
        as_u32(&l[0]),
        fmt_f32(as_f32(&l[1])),
        fmt_f32(as_f32(&l[2])),
        fmt_f32(as_f32(&l[3]))
    )
}

fn emit_knob_skin(v: &Val) -> String {
    let l = as_list(v);
    format!(
        "KnobSkin {{ size: {}, inset: {}, face: {}, image: {:?}, radial_x: {}, radial_y: {}, radial_inner: 0x{:08X}, radial_outer: 0x{:08X}, radial_end: {}, pointer: {}, tick: {} }}",
        fmt_f32(as_f32(&l[0])),
        fmt_f32(as_f32(&l[1])),
        emit_control_box(&l[2]),
        as_str(&l[3]),
        fmt_f32(as_f32(&l[4])),
        fmt_f32(as_f32(&l[5])),
        as_u32(&l[6]),
        as_u32(&l[7]),
        fmt_f32(as_f32(&l[8])),
        emit_knob_pointer(&l[9]),
        emit_knob_tick(&l[10])
    )
}

fn emit_switch_skin(v: &Val) -> String {
    let l = as_list(v);
    format!(
        "SwitchSkin {{ width: {}, height: {}, slot: {}, thumb: {}, thumb_size: {}, thumb_inset: {} }}",
        fmt_f32(as_f32(&l[0])),
        fmt_f32(as_f32(&l[1])),
        emit_control_box(&l[2]),
        emit_control_box(&l[3]),
        fmt_f32(as_f32(&l[4])),
        fmt_f32(as_f32(&l[5]))
    )
}

fn emit_tab_skin(v: &Val) -> String {
    let l = as_list(v);
    format!(
        "TabSkin {{ text: {}, active: {}, line: 0x{:08X}, line_width: {}, rule: 0x{:08X} }}",
        emit_control_text(&l[0]),
        emit_control_text(&l[1]),
        as_u32(&l[2]),
        fmt_f32(as_f32(&l[3])),
        as_u32(&l[4])
    )
}

fn emit_key_skin(v: &Val) -> String {
    let l = as_list(v);
    format!(
        "KeySkin {{ drawn: {}, box_: {}, wall: {}, wall_top: 0x{:08X}, wall_bottom: 0x{:08X}, wall_edge: {}, wall_edge_colour: 0x{:08X}, press: {}, ink: 0x{:08X} }}",
        as_bool(&l[0]),
        emit_control_box(&l[1]),
        fmt_f32(as_f32(&l[2])),
        as_u32(&l[3]),
        as_u32(&l[4]),
        fmt_f32(as_f32(&l[5])),
        as_u32(&l[6]),
        fmt_f32(as_f32(&l[7])),
        as_u32(&l[8])
    )
}

fn emit_node_skin(v: &Val) -> String {
    let l = as_list(v);
    format!(
        "NodeSkin {{ face: {}, name: {}, detail: 0x{:08X}, icon: {}, fixed_border: {} }}",
        emit_key_skin(&l[0]),
        emit_control_text(&l[1]),
        as_u32(&l[2]),
        emit_control_box(&l[3]),
        as_bool(&l[4])
    )
}

fn emit_display_skin(v: &Val) -> String {
    let l = as_list(v);
    format!(
        "DisplaySkin {{ face: {}, text: {}, glow: 0x{:08X}, glow_x: {}, glow_y: {}, glow_blur: {} }}",
        emit_key_skin(&l[0]),
        emit_control_text(&l[1]),
        as_u32(&l[2]),
        fmt_f32(as_f32(&l[3])),
        fmt_f32(as_f32(&l[4])),
        fmt_f32(as_f32(&l[5]))
    )
}

fn emit_backdrop_ref(v: &Val) -> String {
    let l = as_list(v);
    let colour = as_u32(&l[0]);
    let ident = as_ident(&l[1]);
    let layers = if ident == "nullptr" {
        "&[]".to_string()
    } else {
        format!("&{}", ident.to_ascii_uppercase())
    };
    format!("Backdrop {{ colour: 0x{:08X}, layers: {} }}", colour, layers)
}

fn emit_backdrop_layer(v: &Val) -> String {
    let l = as_list(v);
    let stop_count = as_i32(&l[15]) as usize;
    let raw_stops = as_list(&l[16]);
    let mut stops_out = Vec::new();

    for i in 0..4 {
        if i < raw_stops.len() {
            let s = as_list(&raw_stops[i]);
            stops_out.push(format!(
                "BackdropStop {{ colour: 0x{:08X}, at: {}, px: {} }}",
                as_u32(&s[0]),
                fmt_f32(as_f32(&s[1])),
                as_bool(&s[2])
            ));
        } else {
            stops_out.push("BackdropStop { colour: 0, at: 0.0, px: false }".to_string());
        }
    }

    format!(
        "BackdropLayer {{ kind: {}, image: {:?}, place_x: {}, offset_x: {}, place_y: {}, offset_y: {}, size_mode: {}, width: {}, width_unit: {}, height: {}, height_unit: {}, repeat_x: {}, repeat_y: {}, angle: {}, repeating: {}, stop_count: {}, stops: [{}] }}",
        as_i32(&l[0]),
        as_str(&l[1]),
        fmt_f32(as_f32(&l[2])),
        fmt_f32(as_f32(&l[3])),
        fmt_f32(as_f32(&l[4])),
        fmt_f32(as_f32(&l[5])),
        as_i32(&l[6]),
        fmt_f32(as_f32(&l[7])),
        as_i32(&l[8]),
        fmt_f32(as_f32(&l[9])),
        as_i32(&l[10]),
        as_bool(&l[11]),
        as_bool(&l[12]),
        fmt_f32(as_f32(&l[13])),
        as_bool(&l[14]),
        stop_count,
        stops_out.join(", ")
    )
}

fn parse_named_brace(src: &str, marker: &str) -> Val {
    let idx = src.find(marker).unwrap_or_else(|| panic!("marker not found: {marker}"));
    let after = &src[idx + marker.len()..];
    let brace = after.find('{').unwrap();
    let mut p = Parser::new(&after[brace..]);
    p.parse_val()
}

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let repo_root = manifest_dir.parent().unwrap();
    let tokens_path = repo_root.join("core/src/uiclient/ThemeTokens.generated.h");
    let controls_path = repo_root.join("core/src/uiclient/ThemeControls.generated.h");

    println!("cargo:rerun-if-changed={}", tokens_path.display());
    println!("cargo:rerun-if-changed={}", controls_path.display());

    weak_link_for_old_ios();

    let tokens_src = fs::read_to_string(&tokens_path).expect("read ThemeTokens.generated.h");
    let controls_src = fs::read_to_string(&controls_path).expect("read ThemeControls.generated.h");

    let mut out = String::new();
    out.push_str("// Auto-generated by nano-rune/build.rs from core/src/uiclient/Theme*.generated.h\n\n");

    // 1. Parse ThemeTokens struct fields in order
    let token_field_names = [
        "accent",
        "accent_hover",
        "accent_dark",
        "success",
        "info",
        "error",
        "warning",
        "bg_primary",
        "bg_secondary",
        "bg_tertiary",
        "bg_surface",
        "bg_elevated",
        "bg_panel",
        "bg_card",
        "bg_input",
        "bg_header",
        "bg_footer",
        "text_primary",
        "text_secondary",
        "text_tertiary",
        "text_muted",
        "text_on_dark",
        "border_light",
        "border_medium",
        "border_strong",
        "control_bg",
        "control_knob_bg",
        "control_border",
        "control_indicator",
        "knob_ring_start",
        "knob_ring_end",
        "knob_ring_track",
        "toggle_bg",
        "eq_curve_grid",
        "eq_curve_response",
        "eq_curve_handle_stroke",
        "eq_curve_spectrum_fill_top",
        "eq_curve_spectrum_fill_bottom",
        "eq_curve_spectrum_line",
        "eq_curve_tooltip_bg",
        "eq_curve_tooltip_text",
        "overlay_light",
        "modal_bg",
        "modal_bg_raised",
        "modal_border",
        "modal_border_medium",
        "modal_text",
        "modal_text_secondary",
        "modal_text_muted",
        "window_border",
        "button_bg",
        "button_border",
        "effect_shell_title_ink",
        "effect_shell_value_ink",
        "preset_favorite",
        "preset_unsaved_ink",
        "preset_unsaved_border",
        "sg_surface",
        "sg_fret",
        "sg_nut",
        "sg_capo",
        "sg_open_slot",
        "sg_dot_fill",
        "sg_dot_edge",
        "sg_dot_text",
        "sg_dim_fill",
        "sg_dim_text",
        "sg_box_line",
        "sg_box_dot",
        "sg_box_text",
    ];

    out.push_str("#[derive(Clone, Copy, Debug)]\npub struct ThemeTokens {\n");

    for f in &token_field_names {
        out.push_str(&format!("    pub {f}: u32,\n"));
    }

    out.push_str("}\n\n");

    // Parse all `inline constexpr ThemeTokens k...{ ... };`
    let mut search_pos = 0;

    while let Some(rel) = tokens_src[search_pos..].find("inline constexpr ThemeTokens ") {
        let start = search_pos + rel + "inline constexpr ThemeTokens ".len();
        let rest = &tokens_src[start..];
        let brace = rest.find('{').unwrap();
        let name = rest[..brace].trim();
        let mut p = Parser::new(&rest[brace..]);
        let val = p.parse_val();
        let vals = as_list(&val);
        assert_eq!(
            vals.len(),
            token_field_names.len(),
            "ThemeTokens {name} field count mismatch"
        );
        out.push_str(&format!(
            "pub const TOKENS_{}: ThemeTokens = ThemeTokens {{\n",
            name.to_ascii_uppercase()
        ));

        for (fname, fval) in token_field_names.iter().zip(vals.iter()) {
            out.push_str(&format!("    {fname}: 0x{:08X},\n", as_u32(fval)));
        }

        out.push_str("};\n\n");
        search_pos = start + brace + p.pos;
    }

    // Parse `kThemes[]`
    let themes_val = parse_named_brace(&tokens_src, "inline constexpr ThemeInfo kThemes[] =");
    out.push_str("#[derive(Clone, Copy, Debug)]\npub struct ThemeInfo {\n    pub id: &'static str,\n    pub label: &'static str,\n    pub dark: bool,\n    pub tokens: &'static ThemeTokens,\n    pub ui_font: &'static str,\n    pub title_font: &'static str,\n}\n\n");
    out.push_str("pub const THEMES: &[ThemeInfo] = &[\n");

    for entry in as_list(&themes_val) {
        let l = as_list(entry);
        let id = as_str(&l[0]);
        let label = as_str(&l[1]);
        let dark = as_bool(&l[2]);
        let tok_ident = as_ident(&l[3]).to_ascii_uppercase();
        let ui_font = as_str(&l[4]);
        let title_font = as_str(&l[5]);
        out.push_str(&format!(
            "    ThemeInfo {{ id: {id:?}, label: {label:?}, dark: {dark}, tokens: &TOKENS_{tok_ident}, ui_font: {ui_font:?}, title_font: {title_font:?} }},\n"
        ));
    }

    out.push_str("];\n\n");

    // 2. Emit ControlSkin structs
    out.push_str(
        r#"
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
"#,
    );

    // Parse all `inline constexpr BackdropLayer kBackdrop_...[] = { ... };`
    let mut bpos = 0;

    while let Some(rel) = controls_src[bpos..].find("inline constexpr BackdropLayer ") {
        let start = bpos + rel + "inline constexpr BackdropLayer ".len();
        let rest = &controls_src[start..];
        let bracket = rest.find('[').unwrap();
        let name = rest[..bracket].trim();
        let eq = rest.find('=').unwrap();
        let brace = rest[eq..].find('{').unwrap() + eq;
        let mut p = Parser::new(&rest[brace..]);
        let val = p.parse_val();
        let layers = as_list(&val);
        out.push_str(&format!(
            "pub const {}: [BackdropLayer; {}] = [\n",
            name.to_ascii_uppercase(),
            layers.len()
        ));

        for layer in layers {
            out.push_str("    ");
            out.push_str(&emit_backdrop_layer(layer));
            out.push_str(",\n");
        }

        out.push_str("];\n");
        bpos = start + brace + p.pos;
    }

    // Parse `kControlSkins[]`
    let skins_val = parse_named_brace(&controls_src, "inline constexpr ControlSkin kControlSkins[] =");
    out.push_str("\npub const CONTROL_SKINS: &[ControlSkin] = &[\n");

    for skin in as_list(&skins_val) {
        let l = as_list(skin);
        let keys = as_list(&l[25]);
        let nodes = as_list(&l[26]);
        let bd = as_list(&l[29]);
        out.push_str(&format!(
            "    ControlSkin {{\n        id: {:?},\n        knob: {},\n        label: {},\n        value: {},\n        switch_off: {},\n        switch_on: {},\n        tabs: {},\n        group: {},\n        group_title: {},\n        shell: {},\n        section: {},\n        art: {},\n        card: {},\n        card_padding: {},\n        card_title: {},\n        card_range: {},\n        plot: {},\n        body: {},\n        title: {},\n        title_scale: {},\n        cheek_width: {},\n        cheek_radius: {},\n        gauge_face: {:?},\n        gauge_width: {},\n        gauge_height: {},\n        keys: KeySkins {{ plain: {}, on: {}, primary: {}, tool: {}, nav: {} }},\n        nodes: NodeSkins {{ plain: {}, selected: {} }},\n        preset_display: {},\n        tempo: {},\n        backdrops: Backdrops {{\n            header: {},\n            control_bar: {},\n            chain: {},\n            main: {},\n            stage: {},\n            footer: {},\n            shell: {},\n            modal: {},\n            modal_header: {},\n            cheek_left: {},\n            cheek_right: {},\n            key_plain: {},\n            key_on: {},\n            key_primary: {},\n            key_tool: {},\n            key_nav: {},\n            node_plain: {},\n            node_selected: {},\n            preset_display: {},\n            tempo: {},\n        }},\n    }},\n",
            as_str(&l[0]),
            emit_knob_skin(&l[1]),
            emit_control_text(&l[2]),
            emit_control_text(&l[3]),
            emit_switch_skin(&l[4]),
            emit_switch_skin(&l[5]),
            emit_tab_skin(&l[6]),
            emit_control_box(&l[7]),
            emit_control_text(&l[8]),
            emit_control_box(&l[9]),
            emit_control_box(&l[10]),
            emit_control_box(&l[11]),
            emit_control_box(&l[12]),
            fmt_f32(as_f32(&l[13])),
            emit_control_text(&l[14]),
            emit_control_text(&l[15]),
            emit_control_box(&l[16]),
            emit_control_text(&l[17]),
            emit_control_text(&l[18]),
            fmt_f32(as_f32(&l[19])),
            fmt_f32(as_f32(&l[20])),
            fmt_f32(as_f32(&l[21])),
            as_str(&l[22]),
            fmt_f32(as_f32(&l[23])),
            fmt_f32(as_f32(&l[24])),
            emit_key_skin(&keys[0]), emit_key_skin(&keys[1]), emit_key_skin(&keys[2]), emit_key_skin(&keys[3]), emit_key_skin(&keys[4]),
            emit_node_skin(&nodes[0]), emit_node_skin(&nodes[1]),
            emit_display_skin(&l[27]),
            emit_display_skin(&l[28]),
            emit_backdrop_ref(&bd[0]), emit_backdrop_ref(&bd[1]), emit_backdrop_ref(&bd[2]), emit_backdrop_ref(&bd[3]),
            emit_backdrop_ref(&bd[4]), emit_backdrop_ref(&bd[5]), emit_backdrop_ref(&bd[6]), emit_backdrop_ref(&bd[7]),
            emit_backdrop_ref(&bd[8]), emit_backdrop_ref(&bd[9]), emit_backdrop_ref(&bd[10]), emit_backdrop_ref(&bd[11]),
            emit_backdrop_ref(&bd[12]), emit_backdrop_ref(&bd[13]), emit_backdrop_ref(&bd[14]), emit_backdrop_ref(&bd[15]),
            emit_backdrop_ref(&bd[16]), emit_backdrop_ref(&bd[17]), emit_backdrop_ref(&bd[18]), emit_backdrop_ref(&bd[19]),
        ));
    }

    out.push_str("];\n");

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    fs::write(out_dir.join("theme_generated.rs"), out).expect("write theme_generated.rs");
}

/// iOS 12 (`nano-rune/ios/build.sh legacy`): Rune and its crates import symbols that arrived in
/// iOS 13 to 15 (UniformTypeIdentifiers as a whole, `UIKeyInputF1`, `kCACornerCurveContinuous`,
/// `nw_path_is_constrained`, …). Linked strongly, dyld refuses to start the app on iOS 12 before any
/// of our code runs. Weak-linking the frameworks they come from lets the app load; a missing symbol
/// is then null, and only code that reaches one of them fails. Newer deployment targets are untouched.
fn weak_link_for_old_ios() {
    println!("cargo:rerun-if-env-changed=IPHONEOS_DEPLOYMENT_TARGET");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("ios") {
        return;
    }

    let major = env::var("IPHONEOS_DEPLOYMENT_TARGET")
        .ok()
        .and_then(|v| v.split('.').next().and_then(|m| m.parse::<u32>().ok()))
        .unwrap_or(u32::MAX);

    if major >= 13 {
        return;
    }

    for framework in [
        "UIKit",
        "QuartzCore",
        "CoreText",
        "Network",
        "UniformTypeIdentifiers",
        "PhotosUI",
        "AVFoundation",
        "Metal",
        "Foundation",
        "CoreGraphics",
        "Security",
        "AudioToolbox",
    ] {
        println!("cargo:rustc-link-arg-bins=-Wl,-weak_framework,{framework}");
    }
}

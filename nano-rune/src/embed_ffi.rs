//! C ABI for embedding the Rust Rune UI directly inside a host native window
//! (e.g., JUCE `RuneUiEditor` via `rune::embed::LayerHost::from_window_handle_app`),
//! keeping 100% of audio processing inside JUCE.

#![allow(unsafe_code)]
#![allow(clippy::missing_safety_doc)]

use crate::app_state::AppState;
use crate::assets::EMBEDDED_FONTS;
use crate::bridge::{EmbeddedHostLink, RuneHostCallbacks};
use crate::{on_key_app, poll_app, setup_app, ui};
use rune::embed::LayerHost;
use rune::raw_window_handle::{
    RawDisplayHandle, RawWindowHandle, Win32WindowHandle, WindowsDisplayHandle,
};
use rune::{App, AppSpec, Cursor, Key, KeyEvent, Mods, PointerButton, Waker, WheelEvent};
use std::collections::VecDeque;
use std::ffi::{CStr, c_char, c_void};
use std::num::NonZeroIsize;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub struct RuneUiInstance {
    host: LayerHost<AppState>,
    inbox: Arc<Mutex<VecDeque<String>>>,
    high_surrogate: Option<u16>,
    wake_after_secs: Option<f64>,
}

#[unsafe(no_mangle)]
pub extern "C" fn rune_ui_abi_version() -> u32 {
    1
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rune_ui_create(
    hwnd: *mut c_void,
    hinstance: *mut c_void,
    logical_w: f32,
    logical_h: f32,
    scale: f32,
    asset_root_utf8: *const c_char,
    callbacks: *const RuneHostCallbacks,
) -> *mut RuneUiInstance {
    let res = catch_unwind(AssertUnwindSafe(|| -> Option<Box<RuneUiInstance>> {
        let hwnd_nz = NonZeroIsize::new(hwnd as isize)?;
        if callbacks.is_null() {
            return None;
        }
        let cb = unsafe { *callbacks };
        let asset_root = if asset_root_utf8.is_null() {
            crate::assets::resolve_ui_asset_root()
        } else {
            let raw = unsafe { CStr::from_ptr(asset_root_utf8) }
                .to_string_lossy()
                .into_owned();
            let p = PathBuf::from(&raw);
            if p.join("data/effect-presentation.json").exists() {
                p
            } else if p.join("ui/data/effect-presentation.json").exists() {
                p.join("ui")
            } else {
                crate::assets::resolve_ui_asset_root()
            }
        };

        let inbox = Arc::new(Mutex::new(VecDeque::new()));
        let link = EmbeddedHostLink::new(cb, Arc::clone(&inbox));

        let wake_cb = cb.wake_host;
        let wake_ud = cb.user_data as usize;
        let wake: Waker = Arc::new(move || {
            if let Some(f) = wake_cb {
                f(wake_ud as *mut c_void);
            }
        });

        let display = RawDisplayHandle::Windows(WindowsDisplayHandle::new());
        let mut wh = Win32WindowHandle::new(hwnd_nz);
        wh.hinstance = NonZeroIsize::new(hinstance as isize);
        let window = RawWindowHandle::Win32(wh);

        let spec = AppSpec::<AppState> {
            title: "Soundshed Guitar (Rune)",
            size: (logical_w.max(64.0), logical_h.max(64.0)),
            min_size: Some((640.0, 400.0)),
            init: AppState::new,
            view: ui::shell::view,
            fonts: EMBEDDED_FONTS,
            families: ("Inter", "ui-monospace"),
            setup: Some(setup_app),
            poll: Some(poll_app),
            on_key: Some(on_key_app),
            scenes: &[],
        };

        let app = App::new_with(spec, move || AppState::new_embedded(asset_root, link))
            .recover_panics(true);

        let mut host = unsafe {
            LayerHost::from_window_handle_app(
                display,
                window,
                app,
                (logical_w.max(64.0), logical_h.max(64.0)),
                scale.max(1.0),
                true,
                wake,
            )
        }
        .map_err(|e| {
            eprintln!("[nano-rune-embed] LayerHost creation failed: {e}");
            e
        })
        .ok()?
        .with_system_clipboard();

        host.runtime_mut().set_in_window_popup_menus(true);
        Some(Box::new(RuneUiInstance {
            host,
            inbox,
            high_surrogate: None,
            wake_after_secs: None,
        }))
    }));

    match res {
        Ok(Some(boxed)) => Box::into_raw(boxed),
        _ => std::ptr::null_mut(),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rune_ui_destroy(inst: *mut RuneUiInstance) {
    if inst.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let mut boxed = unsafe { Box::from_raw(inst) };
        boxed.host.detach_surface();
        drop(boxed);
    }));
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rune_ui_push_message(inst: *mut RuneUiInstance, json_utf8: *const c_char) {
    if inst.is_null() || json_utf8.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let inst = unsafe { &*inst };
        if let Ok(s) = unsafe { CStr::from_ptr(json_utf8) }.to_str() {
            let mut q = inst.inbox.lock().unwrap_or_else(|e| e.into_inner());
            if q.len() >= 4096 {
                q.pop_front();
            }
            q.push_back(s.to_owned());
        }
    }));
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rune_ui_resize(
    inst: *mut RuneUiInstance,
    logical_w: f32,
    logical_h: f32,
    scale: f32,
) {
    if inst.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let inst = unsafe { &mut *inst };
        inst.host
            .resize((logical_w.max(1.0), logical_h.max(1.0)), scale.max(1.0));
    }));
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rune_ui_set_window_origin(inst: *mut RuneUiInstance, px_x: i32, px_y: i32) {
    if inst.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let inst = unsafe { &mut *inst };
        inst.host.runtime_mut().set_window_pixels(Some((px_x, px_y)));
    }));
}

/// Steps one frame and returns bitflags: bit 0 = drew, bit 1 = animating.
///
/// Every call presents, and so can wait for the display's refresh, even with nothing new to
/// show. Call it after input, a resize, a pushed message or `wake_host`, again on the next tick
/// while bit 1 is set, and when `rune_ui_wake_after` says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rune_ui_frame(inst: *mut RuneUiInstance) -> u32 {
    if inst.is_null() {
        return 0;
    }
    catch_unwind(AssertUnwindSafe(|| {
        let inst = unsafe { &mut *inst };
        let f = inst.host.frame();
        inst.wake_after_secs = f.wake_after_secs;
        (if f.drew { 1 } else { 0 }) | (if f.animating { 2 } else { 0 })
    }))
    .unwrap_or(0)
}

/// Seconds from the last `rune_ui_frame` until a timer needs another one, or negative for none.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rune_ui_wake_after(inst: *const RuneUiInstance) -> f64 {
    if inst.is_null() {
        return -1.0;
    }
    unsafe { &*inst }.wake_after_secs.unwrap_or(-1.0)
}

#[inline]
fn to_view_pt(inst: &RuneUiInstance, phys_x: f32, phys_y: f32) -> (f32, f32) {
    let s = inst.host.runtime().input_scale().max(0.1);
    (phys_x / s, phys_y / s)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rune_ui_pointer_move(
    inst: *mut RuneUiInstance,
    phys_x: f32,
    phys_y: f32,
) {
    if inst.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let inst = unsafe { &mut *inst };
        let (x, y) = to_view_pt(inst, phys_x, phys_y);
        inst.host.runtime_mut().pointer_move(x, y);
    }));
}

/// `button`: 0 = Left, 1 = Right, 2 = Middle, 3 = Back, 4 = Forward.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rune_ui_pointer_button(
    inst: *mut RuneUiInstance,
    phys_x: f32,
    phys_y: f32,
    button: u8,
    down: u8,
) {
    if inst.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let inst = unsafe { &mut *inst };
        let (x, y) = to_view_pt(inst, phys_x, phys_y);
        let rt = inst.host.runtime_mut();
        match (button, down != 0) {
            (0, true) => rt.pointer_down(x, y),
            (0, false) => rt.pointer_up(x, y),
            (1, true) => rt.secondary_down(x, y),
            (1, false) => rt.secondary_up(x, y),
            (2, true) => rt.button_down(x, y, PointerButton::Middle),
            (2, false) => rt.button_up(x, y, PointerButton::Middle),
            (3, true) => rt.button_down(x, y, PointerButton::Back),
            (3, false) => rt.button_up(x, y, PointerButton::Back),
            (4, true) => rt.button_down(x, y, PointerButton::Forward),
            (4, false) => rt.button_up(x, y, PointerButton::Forward),
            _ => {}
        }
    }));
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rune_ui_pointer_leave(inst: *mut RuneUiInstance) {
    if inst.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let inst = unsafe { &mut *inst };
        inst.host.runtime_mut().pointer_leave();
    }));
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rune_ui_pointer_cancel(inst: *mut RuneUiInstance) {
    if inst.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let inst = unsafe { &mut *inst };
        inst.host.runtime_mut().cancel_pointer();
    }));
}

#[inline]
fn decode_mods(bits: u8) -> Mods {
    let shift = (bits & 1) != 0;
    let ctrl = (bits & 2) != 0;
    let alt = (bits & 4) != 0;
    let win = (bits & 8) != 0;
    Mods {
        shift,
        ctrl,
        alt,
        logo: win,
        // On Windows, Rune uses `cmd` for primary Ctrl shortcuts.
        cmd: ctrl || win,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rune_ui_wheel(
    inst: *mut RuneUiInstance,
    phys_x: f32,
    phys_y: f32,
    dx_notches: f32,
    dy_notches: f32,
    mods_bits: u8,
) {
    if inst.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let inst = unsafe { &mut *inst };
        let (x, y) = to_view_pt(inst, phys_x, phys_y);
        let scale_pt = 48.0_f32;
        let ev = WheelEvent::new(dx_notches * scale_pt, dy_notches * scale_pt)
            .at(x, y)
            .mods(decode_mods(mods_bits))
            .notch(true)
            .ticks(Some(if dy_notches.abs() >= dx_notches.abs() {
                dy_notches
            } else {
                dx_notches
            }));
        inst.host.runtime_mut().wheel_event(ev);
    }));
}

fn map_vk_to_key(vk: u32, mods: Mods, is_key_up: bool) -> Option<Key> {
    let allow_printable = is_key_up || mods.ctrl || mods.alt;
    match vk {
        0x08 => Some(Key::Backspace),
        0x09 => Some(Key::Tab),
        0x0D => Some(Key::Enter),
        0x1B => Some(Key::Escape),
        0x21 => Some(Key::PageUp),
        0x22 => Some(Key::PageDown),
        0x23 => Some(Key::End),
        0x24 => Some(Key::Home),
        0x25 => Some(Key::Left),
        0x26 => Some(Key::Up),
        0x27 => Some(Key::Right),
        0x28 => Some(Key::Down),
        0x2E => Some(Key::Delete),
        // Function keys F1..F12 (needed for F2 scene/node rename & Automation Key Learn)
        0x70..=0x7B => Some(Key::Text(format!("F{}", vk - 0x6F))),
        // Numpad +/- for zoom shortcuts when Ctrl is held
        0x6B if mods.ctrl => Some(Key::Text("+".to_string())),
        0x6D if mods.ctrl => Some(Key::Text("-".to_string())),
        // Printable keys on Ctrl/Alt chords (WM_KEYDOWN) AND on WM_KEYUP (so WM_CHAR presses release cleanly)
        0x20 if allow_printable => Some(Key::Text(" ".to_string())),
        0x30..=0x39 if allow_printable => Some(Key::Text(((vk as u8) as char).to_string())),
        0x41..=0x5A if allow_printable => {
            let ch = ((vk as u8) as char).to_ascii_lowercase();
            Some(Key::Text(ch.to_string()))
        }
        0xBA if allow_printable => Some(Key::Text(";".to_string())),
        0xBB if allow_printable => Some(Key::Text("=".to_string())),
        0xBC if allow_printable => Some(Key::Text(",".to_string())),
        0xBD if allow_printable => Some(Key::Text("-".to_string())),
        0xBE if allow_printable => Some(Key::Text(".".to_string())),
        0xBF if allow_printable => Some(Key::Text("/".to_string())),
        0xC0 if allow_printable => Some(Key::Text("`".to_string())),
        0xDB if allow_printable => Some(Key::Text("[".to_string())),
        0xDC if allow_printable => Some(Key::Text("\\".to_string())),
        0xDD if allow_printable => Some(Key::Text("]".to_string())),
        0xDE if allow_printable => Some(Key::Text("'".to_string())),
        _ => None,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rune_ui_key(
    inst: *mut RuneUiInstance,
    vk: u32,
    mods_bits: u8,
    down: u8,
    repeat: u8,
) {
    if inst.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let inst = unsafe { &mut *inst };
        let mods = decode_mods(mods_bits);
        let Some(key) = map_vk_to_key(vk, mods, down == 0) else {
            return;
        };
        let ev = KeyEvent { key, mods };
        let rt = inst.host.runtime_mut();
        if down != 0 {
            if repeat != 0 {
                rt.repeat_key(ev);
            } else {
                rt.key(ev);
            }
        } else {
            rt.key_up(ev);
        }
    }));
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rune_ui_char(
    inst: *mut RuneUiInstance,
    utf16_unit: u32,
    mods_bits: u8,
) {
    if inst.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let inst = unsafe { &mut *inst };
        let unit = utf16_unit as u16;
        // Ignore control chars handled by WM_KEYDOWN
        if unit < 0x20 || unit == 0x7F {
            return;
        }
        let ch = if (0xD800..=0xDBFF).contains(&unit) {
            inst.high_surrogate = Some(unit);
            return;
        } else if (0xDC00..=0xDFFF).contains(&unit) {
            if let Some(hi) = inst.high_surrogate.take() {
                let cp = 0x10000 + (((hi as u32 - 0xD800) << 10) | (unit as u32 - 0xDC00));
                char::from_u32(cp)
            } else {
                None
            }
        } else {
            inst.high_surrogate = None;
            char::from_u32(unit as u32)
        };
        if let Some(c) = ch {
            let ev = KeyEvent {
                key: Key::Text(c.to_string()),
                mods: decode_mods(mods_bits),
            };
            inst.host.runtime_mut().key(ev);
        }
    }));
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rune_ui_focus(inst: *mut RuneUiInstance, focused: u8) {
    if inst.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let inst = unsafe { &mut *inst };
        inst.host.runtime_mut().window_focus(focused != 0);
    }));
}

/// Returns cursor ID for Win32 `WM_SETCURSOR`:
/// 0=Default, 1=Pointer, 2=Text, 3=ResizeEw, 4=ResizeNs, 5=Grab/Move, 6=NotAllowed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rune_ui_get_cursor(inst: *mut RuneUiInstance) -> u32 {
    if inst.is_null() {
        return 0;
    }
    catch_unwind(AssertUnwindSafe(|| {
        let inst = unsafe { &*inst };
        match inst.host.runtime().cursor() {
            Cursor::Pointer => 1,
            Cursor::Text => 2,
            Cursor::ResizeEw | Cursor::ResizeColumn => 3,
            Cursor::ResizeNs | Cursor::ResizeRow => 4,
            Cursor::Grab | Cursor::Grabbing | Cursor::Move | Cursor::AllScroll => 5,
            Cursor::NotAllowed => 6,
            _ => 0,
        }
    }))
    .unwrap_or(0)
}

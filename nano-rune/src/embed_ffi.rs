//! C ABI for embedding the Rust Rune UI directly inside a host native window
//! (JUCE's `RuneUiEditor`, through `rune::embed::LayerHost`), keeping 100% of audio processing inside
//! JUCE. The window is an HWND on Windows, a `CAMetalLayer` on macOS and an X11 window on Linux.

#![allow(unsafe_code)]

#[cfg(windows)]
#[path = "embed_ffi_win.rs"]
mod prewarm_win;

use crate::app_state::AppState;
use crate::assets::EMBEDDED_FONTS;
use crate::bridge::{EmbeddedHostLink, HostGate, RuneHostCallbacks};
use crate::{on_key_app, poll_app, setup_app, takes_key, ui};
use rune::embed::LayerHost;
#[cfg(windows)]
use rune::raw_window_handle::{RawDisplayHandle, RawWindowHandle, Win32WindowHandle, WindowsDisplayHandle};
#[cfg(target_os = "linux")]
use rune::raw_window_handle::{RawDisplayHandle, RawWindowHandle, XlibDisplayHandle, XlibWindowHandle};
use rune::{App, AppSpec, Cursor, Key, KeyEvent, Mods, PointerButton, Waker, WheelEvent};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::ffi::{CStr, c_char, c_void};
#[cfg(windows)]
use std::num::NonZeroIsize;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// Serializes process-wide shared GPU initialization between background `rune_ui_prewarm` and
/// main-thread `rune_ui_create` (`attach_layer_host`) so they cannot race on Rune's shared GPU
/// singleton or DX12/Metal/Vulkan device bring-up.
static GPU_INIT_LOCK: Mutex<()> = Mutex::new(());
static GPU_INITIALIZED: AtomicBool = AtomicBool::new(false);

struct RuneUiInner {
    host: LayerHost<AppState>,
    high_surrogate: Option<u16>,
    wake_after_secs: Option<f64>,
}

pub struct RuneUiInstance {
    /// UI-thread-only Rune runtime & input state behind `RefCell` so `rune_ui_push_message` can
    /// access `inbox` via `&RuneUiInstance` without risking `&T`/`&mut T` aliasing UB.
    ui: RefCell<RuneUiInner>,
    inbox: Arc<Mutex<VecDeque<String>>>,
    _host_gate: HostGateGuard,
}

#[unsafe(no_mangle)]
pub extern "C" fn rune_ui_abi_version() -> u32 {
    // 2: rune_ui_takes_key.
    2
}

/// Warms Rune's shared GPU device and initial shader pipelines ahead of `rune_ui_create`,
/// intended to run on a background thread while the host initializes its engine and audio
/// device (parallel to `LaunchWebViewWarmup`). Safe to call once or multiple times; no-op on
/// subsequent calls.
#[unsafe(no_mangle)]
pub extern "C" fn rune_ui_prewarm() {
    static PREWARM_ONCE: std::sync::Once = std::sync::Once::new();
    PREWARM_ONCE.call_once(|| {
        let _guard = GPU_INIT_LOCK.lock().unwrap_or_else(|e| e.into_inner());

        // If `rune_ui_create` already initialized the shared GPU, prewarm is a fast no-op.
        if GPU_INITIALIZED.load(Ordering::Acquire) {
            return;
        }

        let ok = catch_unwind(AssertUnwindSafe(|| {
            #[cfg(windows)]
            {
                prewarm_win::prewarm_windows_desktop_gpu()
            }
            #[cfg(not(windows))]
            {
                rune::prewarm_gpu();
                true
            }
        }))
        .unwrap_or(false);

        if ok {
            GPU_INITIALIZED.store(true, Ordering::Release);
        }
    });
}

/// Clears the shared `HostGate` on drop so neither Rune's worker waker nor `EmbeddedHostLink`
/// can invoke callbacks against a destroyed host after `rune_ui_destroy`.
struct HostGateGuard(HostGate);

impl Drop for HostGateGuard {
    fn drop(&mut self) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

/// Attaches `app` to the host's `window`, drawing with the GPU API of the platform.
///
/// # Safety
/// `window` and `display` as `rune_ui_create` takes them, alive until the host is dropped.
#[cfg_attr(target_os = "macos", allow(unused_variables))]
unsafe fn attach_layer_host(
    window: *mut c_void,
    display: *mut c_void,
    app: App<AppState>,
    size: (f32, f32),
    scale: f32,
    wake: Waker,
) -> Option<LayerHost<AppState>> {
    // Wait for any in-flight `rune_ui_prewarm` to finish initializing the shared GPU before
    // attaching a live host surface, and mark the GPU initialized so a late prewarm skips work.
    let _gpu_guard = GPU_INIT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    #[cfg(windows)]
    let made = {
        let mut handle = Win32WindowHandle::new(NonZeroIsize::new(window as isize)?);
        handle.hinstance = NonZeroIsize::new(display as isize);
        unsafe {
            LayerHost::from_window_handle_app(
                RawDisplayHandle::Windows(WindowsDisplayHandle::new()),
                RawWindowHandle::Win32(handle),
                // JUCE already paces draws to vblank. Keep a queued animation frame from
                // adding another refresh of latency to the next knob move.
                app.frame_latency(1),
                size,
                scale,
                true,
                wake,
            )
        }
    };
    #[cfg(target_os = "linux")]
    let made = {
        let display = std::ptr::NonNull::new(display)?;
        unsafe {
            LayerHost::from_window_handle_app(
                RawDisplayHandle::Xlib(XlibDisplayHandle::new(Some(display), 0)),
                RawWindowHandle::Xlib(XlibWindowHandle::new(window as std::ffi::c_ulong)),
                app,
                size,
                scale,
                true,
                wake,
            )
        }
    };
    #[cfg(target_os = "macos")]
    let made = unsafe { LayerHost::from_core_animation_layer_app(window, app, size, scale, true, wake) };

    let host = made
        .map_err(|e| eprintln!("[nano-rune-embed] LayerHost creation failed: {e}"))
        .ok();

    if host.is_some() {
        GPU_INITIALIZED.store(true, Ordering::Release);
    }

    host
}

/// `window` and `display`: an `HWND` and the module's `HINSTANCE` on Windows, a `CAMetalLayer *` and
/// null on macOS, an X11 `Window` and its `Display *` on Linux. Null when the UI can't start.
///
/// # Safety
/// `window` (and `display` where required by the platform) must remain valid until `rune_ui_destroy`.
/// `asset_root_utf8` must be null or a valid NUL-terminated UTF-8 string; `callbacks` must point to a
/// readable `RuneHostCallbacks` struct for the duration of this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rune_ui_create(
    window: *mut c_void,
    display: *mut c_void,
    logical_w: f32,
    logical_h: f32,
    scale: f32,
    asset_root_utf8: *const c_char,
    callbacks: *const RuneHostCallbacks,
) -> *mut RuneUiInstance {
    let res = catch_unwind(AssertUnwindSafe(|| -> Option<Box<RuneUiInstance>> {
        if window.is_null() || callbacks.is_null() {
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
        let host_gate: HostGate = Arc::new(Mutex::new(Some(cb.user_data as usize)));
        let host_gate_guard = HostGateGuard(Arc::clone(&host_gate));
        let link = EmbeddedHostLink::new(cb, Arc::clone(&inbox), Arc::clone(&host_gate));

        let wake_cb = cb.wake_host;
        let wake_ud = Arc::clone(&host_gate);
        let wake: Waker = Arc::new(move || {
            let ud = wake_ud.lock().unwrap_or_else(|e| e.into_inner());

            if let (Some(f), Some(ud)) = (wake_cb, *ud) {
                f(ud as *mut c_void);
            }
        });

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

        let size = (logical_w.max(64.0), logical_h.max(64.0));
        let app = App::new_with(spec, move || {
            let mut state = AppState::new_embedded(asset_root, link);
            state.viewport = [size.0, size.1];
            state
        })
        .recover_panics(true);

        let mut host =
            unsafe { attach_layer_host(window, display, app, size, scale.max(1.0), wake) }?.with_system_clipboard();

        host.runtime_mut().set_in_window_popup_menus(true);
        Some(Box::new(RuneUiInstance {
            ui: RefCell::new(RuneUiInner {
                host,
                high_surrogate: None,
                wake_after_secs: None,
            }),
            inbox,
            _host_gate: host_gate_guard,
        }))
    }));

    match res {
        Ok(Some(boxed)) => Box::into_raw(boxed),
        _ => std::ptr::null_mut(),
    }
}

/// # Safety
/// `inst` must be null or a live pointer returned by `rune_ui_create` not yet destroyed, called on
/// the UI thread with no concurrent calls using `inst`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rune_ui_destroy(inst: *mut RuneUiInstance) {
    if inst.is_null() {
        return;
    }

    let _ = catch_unwind(AssertUnwindSafe(|| {
        let boxed = unsafe { Box::from_raw(inst) };

        if let Ok(mut inner) = boxed.ui.try_borrow_mut() {
            inner.host.detach_surface();
        }

        drop(boxed);
    }));
}

/// # Safety
/// `inst` must be null or a live `RuneUiInstance` pointer; `json_utf8` must be null or a valid
/// NUL-terminated UTF-8 string. May be called from any thread while `inst` is alive.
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

/// # Safety
/// `inst` must be null or a live `RuneUiInstance` pointer accessed on the UI thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rune_ui_resize(inst: *mut RuneUiInstance, logical_w: f32, logical_h: f32, scale: f32) {
    if inst.is_null() {
        return;
    }

    let _ = catch_unwind(AssertUnwindSafe(|| {
        let inst = unsafe { &*inst };
        let mut inner = inst.ui.borrow_mut();
        inner
            .host
            .resize((logical_w.max(1.0), logical_h.max(1.0)), scale.max(1.0));
    }));
}

/// # Safety
/// `inst` must be null or a live `RuneUiInstance` pointer accessed on the UI thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rune_ui_set_window_origin(inst: *mut RuneUiInstance, px_x: i32, px_y: i32) {
    if inst.is_null() {
        return;
    }

    let _ = catch_unwind(AssertUnwindSafe(|| {
        let inst = unsafe { &*inst };
        let mut inner = inst.ui.borrow_mut();
        inner.host.runtime_mut().set_window_pixels(Some((px_x, px_y)));
    }));
}

/// Steps one frame and returns bitflags: bit 0 = drew, bit 1 = animating.
///
/// Every call presents, and so can wait for the display's refresh, even with nothing new to
/// show. Call it after input, a resize, a pushed message or `wake_host`, again on the next tick
/// while bit 1 is set, and when `rune_ui_wake_after` says.
///
/// # Safety
/// `inst` must be null or a live `RuneUiInstance` pointer accessed on the UI thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rune_ui_frame(inst: *mut RuneUiInstance) -> u32 {
    if inst.is_null() {
        return 0;
    }

    catch_unwind(AssertUnwindSafe(|| {
        let inst = unsafe { &*inst };
        let mut inner = inst.ui.borrow_mut();
        let f = inner.host.frame();
        inner.wake_after_secs = f.wake_after_secs;
        (if f.drew { 1 } else { 0 }) | (if f.animating { 2 } else { 0 })
    }))
    .unwrap_or(0)
}

/// Seconds from the last `rune_ui_frame` until a timer needs another one, or negative for none.
///
/// # Safety
/// `inst` must be null or a live `RuneUiInstance` pointer accessed on the UI thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rune_ui_wake_after(inst: *const RuneUiInstance) -> f64 {
    if inst.is_null() {
        return -1.0;
    }

    catch_unwind(AssertUnwindSafe(|| {
        let inst = unsafe { &*inst };
        inst.ui.borrow().wake_after_secs.unwrap_or(-1.0)
    }))
    .unwrap_or(-1.0)
}

#[inline]
fn to_view_pt(inner: &RuneUiInner, phys_x: f32, phys_y: f32) -> (f32, f32) {
    let s = inner.host.runtime().input_scale().max(0.1);
    (phys_x / s, phys_y / s)
}

/// # Safety
/// `inst` must be null or a live `RuneUiInstance` pointer accessed on the UI thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rune_ui_pointer_move(inst: *mut RuneUiInstance, phys_x: f32, phys_y: f32) {
    if inst.is_null() {
        return;
    }

    let _ = catch_unwind(AssertUnwindSafe(|| {
        let inst = unsafe { &*inst };
        let mut inner = inst.ui.borrow_mut();
        let (x, y) = to_view_pt(&inner, phys_x, phys_y);
        inner.host.runtime_mut().pointer_move(x, y);
    }));
}

/// `button`: 0 = Left, 1 = Right, 2 = Middle, 3 = Back, 4 = Forward.
///
/// # Safety
/// `inst` must be null or a live `RuneUiInstance` pointer accessed on the UI thread.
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
        let inst = unsafe { &*inst };
        let mut inner = inst.ui.borrow_mut();
        let (x, y) = to_view_pt(&inner, phys_x, phys_y);
        let rt = inner.host.runtime_mut();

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

/// # Safety
/// `inst` must be null or a live `RuneUiInstance` pointer accessed on the UI thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rune_ui_pointer_leave(inst: *mut RuneUiInstance) {
    if inst.is_null() {
        return;
    }

    let _ = catch_unwind(AssertUnwindSafe(|| {
        let inst = unsafe { &*inst };
        inst.ui.borrow_mut().host.runtime_mut().pointer_leave();
    }));
}

/// # Safety
/// `inst` must be null or a live `RuneUiInstance` pointer accessed on the UI thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rune_ui_pointer_cancel(inst: *mut RuneUiInstance) {
    if inst.is_null() {
        return;
    }

    let _ = catch_unwind(AssertUnwindSafe(|| {
        let inst = unsafe { &*inst };
        inst.ui.borrow_mut().host.runtime_mut().cancel_pointer();
    }));
}

/// Bits: 1 = Shift, 2 = Ctrl, 4 = Alt (Option), 8 = the Windows key, or Command on macOS.
#[inline]
fn decode_mods(bits: u8) -> Mods {
    let shift = (bits & 1) != 0;
    let ctrl = (bits & 2) != 0;
    let alt = (bits & 4) != 0;
    let win = (bits & 8) != 0;
    // On Windows/Linux, AltGr arrives as Ctrl+Alt; never treat it as a Cmd/Ctrl shortcut.
    let alt_gr = cfg!(not(target_os = "macos")) && ctrl && alt;
    Mods {
        shift,
        ctrl,
        alt,
        logo: win,
        // The modifier of most shortcuts: Command on macOS, Ctrl elsewhere (excluding AltGr).
        cmd: win || (ctrl && !alt_gr && cfg!(not(target_os = "macos"))),
    }
}

/// # Safety
/// `inst` must be null or a live `RuneUiInstance` pointer accessed on the UI thread.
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
        let inst = unsafe { &*inst };
        let mut inner = inst.ui.borrow_mut();
        let (x, y) = to_view_pt(&inner, phys_x, phys_y);
        let scale_pt = 48.0_f32;
        let is_smooth = (mods_bits & 0x10) != 0;
        let mods = decode_mods(mods_bits);
        // Only fold horizontal wheel into ticks when Shift is held, so horizontal trackpad swipes
        // do not turn vertical knobs.
        let ticks = if dy_notches != 0.0 {
            Some(dy_notches)
        } else if mods.shift && dx_notches != 0.0 {
            Some(dx_notches)
        } else {
            None
        };
        let ev = WheelEvent::new(dx_notches * scale_pt, dy_notches * scale_pt)
            .at(x, y)
            .mods(mods)
            .notch(!is_smooth)
            .ticks(ticks);
        inner.host.runtime_mut().wheel_event(ev);
    }));
}

fn map_vk_to_key(vk: u32, mods: Mods, is_key_up: bool) -> Option<Key> {
    // With Option alone a Mac key types a character, which comes through `rune_ui_char`.
    // On Windows/Linux, Ctrl+Alt is AltGr and also types a character via `rune_ui_char`.
    let mac = cfg!(target_os = "macos");
    let alt_gr = !mac && mods.ctrl && mods.alt;
    let shortcut = (!alt_gr && mods.ctrl) || (mac && mods.cmd);
    let allow_printable = is_key_up || shortcut || (!alt_gr && mods.alt && !mac);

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
        0x70..=0x7B => Some(Key::Function((vk - 0x6F) as u8)),
        // Numpad +/- for zoom shortcuts when Ctrl is held
        0x6B if shortcut => Some(Key::Text("+".to_string())),
        0x6D if shortcut => Some(Key::Text("-".to_string())),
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

/// # Safety
/// `inst` must be null or a live `RuneUiInstance` pointer accessed on the UI thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rune_ui_key(inst: *mut RuneUiInstance, vk: u32, mods_bits: u8, down: u8, repeat: u8) {
    if inst.is_null() {
        return;
    }

    let _ = catch_unwind(AssertUnwindSafe(|| {
        let inst = unsafe { &*inst };
        let mut inner = inst.ui.borrow_mut();
        let mods = decode_mods(mods_bits);
        let Some(key) = map_vk_to_key(vk, mods, down == 0) else {
            return;
        };
        let ev = KeyEvent { key, mods };
        let rt = inner.host.runtime_mut();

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

/// 1 when Rune has a use for a key press, 0 when the host should have it (`crate::takes_key`).
/// Asked before the press goes to `rune_ui_key` and `rune_ui_char`, with `vk` and `mods_bits` as
/// they take them and `typed`, the character the key types (0 for none).
///
/// # Safety
/// `inst` must be null or a live `RuneUiInstance` pointer accessed on the UI thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rune_ui_takes_key(inst: *mut RuneUiInstance, vk: u32, mods_bits: u8, typed: u32) -> u8 {
    if inst.is_null() {
        return 0;
    }

    catch_unwind(AssertUnwindSafe(|| {
        let inst = unsafe { &*inst };
        let inner = inst.ui.borrow();
        let mods = decode_mods(mods_bits);
        let key = map_vk_to_key(vk, mods, false).or_else(|| {
            char::from_u32(typed)
                .filter(|c| !c.is_control())
                .map(|c| Key::Text(c.to_string()))
        });

        match key {
            Some(key) => u8::from(takes_key(&inner.host.runtime().state, &KeyEvent { key, mods })),
            None => 0,
        }
    }))
    .unwrap_or(0)
}

/// # Safety
/// `inst` must be null or a live `RuneUiInstance` pointer accessed on the UI thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rune_ui_char(inst: *mut RuneUiInstance, utf16_unit: u32, mods_bits: u8) {
    if inst.is_null() {
        return;
    }

    let _ = catch_unwind(AssertUnwindSafe(|| {
        let inst = unsafe { &*inst };
        let mut inner = inst.ui.borrow_mut();

        let ch = if utf16_unit > 0xFFFF {
            // Full Unicode scalar value (e.g. UTF-32 on macOS/Linux): decode directly without truncating.
            inner.high_surrogate = None;
            char::from_u32(utf16_unit)
        } else {
            let unit = utf16_unit as u16;

            // Ignore control chars handled by WM_KEYDOWN
            if unit < 0x20 || unit == 0x7F {
                return;
            }

            if (0xD800..=0xDBFF).contains(&unit) {
                inner.high_surrogate = Some(unit);
                return;
            } else if (0xDC00..=0xDFFF).contains(&unit) {
                if let Some(hi) = inner.high_surrogate.take() {
                    let cp = 0x10000 + (((hi as u32 - 0xD800) << 10) | (unit as u32 - 0xDC00));
                    char::from_u32(cp)
                } else {
                    None
                }
            } else {
                inner.high_surrogate = None;
                char::from_u32(unit as u32)
            }
        };

        if let Some(c) = ch {
            let mut mods = decode_mods(mods_bits);

            // Option on macOS and AltGr (Ctrl+Alt) on Windows/Linux went into choosing the character.
            if cfg!(target_os = "macos") {
                mods.alt = false;
            } else if mods.ctrl && mods.alt {
                mods.ctrl = false;
                mods.alt = false;
                mods.cmd = false;
            }

            let ev = KeyEvent {
                key: Key::Text(c.to_string()),
                mods,
            };
            inner.host.runtime_mut().key(ev);
        }
    }));
}

/// # Safety
/// `inst` must be null or a live `RuneUiInstance` pointer accessed on the UI thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rune_ui_focus(inst: *mut RuneUiInstance, focused: u8) {
    if inst.is_null() {
        return;
    }

    let _ = catch_unwind(AssertUnwindSafe(|| {
        let inst = unsafe { &*inst };
        inst.ui.borrow_mut().host.runtime_mut().window_focus(focused != 0);
    }));
}

/// The pointer to show, as a number:
/// 0=Default, 1=Pointer, 2=Text, 3=ResizeEw, 4=ResizeNs, 5=Grab/Move, 6=NotAllowed.
///
/// # Safety
/// `inst` must be null or a live `RuneUiInstance` pointer accessed on the UI thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rune_ui_get_cursor(inst: *mut RuneUiInstance) -> u32 {
    if inst.is_null() {
        return 0;
    }

    catch_unwind(AssertUnwindSafe(|| {
        let inst = unsafe { &*inst };
        let inner = inst.ui.borrow();

        match inner.host.runtime().cursor() {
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

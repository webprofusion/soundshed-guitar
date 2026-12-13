#![allow(dead_code)]

use libloading::Library;
use rune::Waker;
use std::ffi::{CStr, CString, c_char, c_void};
use std::path::{Path, PathBuf};
use std::ptr;

type SsgWakeCallback = extern "C" fn(*mut c_void);
type CreateFn = unsafe extern "C" fn(*const c_char, *const c_char) -> *mut c_void;
type DestroyFn = unsafe extern "C" fn(*mut c_void);
type SetWakeFn = unsafe extern "C" fn(*mut c_void, Option<SsgWakeCallback>, *mut c_void);
type SendFn = unsafe extern "C" fn(*mut c_void, *const c_char);
type PollFn = unsafe extern "C" fn(*mut c_void, *mut *mut c_char) -> i32;
type FreeStrFn = unsafe extern "C" fn(*mut c_char);
type ResolveImgFn = unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_char;

extern "C" fn wake_trampoline(user_data: *mut c_void) {
    if !user_data.is_null() {
        let waker = unsafe { &*(user_data as *const Waker) };
        waker();
    }
}

pub struct EngineBridge {
    _lib: Library,
    handle: *mut c_void,
    destroy_fn: DestroyFn,
    set_wake_fn: SetWakeFn,
    send_fn: SendFn,
    poll_fn: PollFn,
    free_str_fn: FreeStrFn,
    resolve_img_fn: ResolveImgFn,
    wake_box: Option<Box<Waker>>,
}

impl EngineBridge {
    pub fn load(profile_dir: Option<&str>, asset_root: &Path) -> Result<Self, String> {
        let dll_path = find_bridge_dll()
            .ok_or_else(|| "soundshed_rune_bridge.dll not found".to_string())?;
        unsafe {
            let lib = Library::new(&dll_path)
                .map_err(|e| format!("failed to load {}: {e}", dll_path.display()))?;
            let create_fn: CreateFn = *lib
                .get::<CreateFn>(b"ssg_bridge_create\0")
                .map_err(|e| e.to_string())?;
            let destroy_fn: DestroyFn = *lib
                .get::<DestroyFn>(b"ssg_bridge_destroy\0")
                .map_err(|e| e.to_string())?;
            let set_wake_fn: SetWakeFn = *lib
                .get::<SetWakeFn>(b"ssg_bridge_set_wake_callback\0")
                .map_err(|e| e.to_string())?;
            let send_fn: SendFn = *lib
                .get::<SendFn>(b"ssg_bridge_send\0")
                .map_err(|e| e.to_string())?;
            let poll_fn: PollFn = *lib
                .get::<PollFn>(b"ssg_bridge_poll\0")
                .map_err(|e| e.to_string())?;
            let free_str_fn: FreeStrFn = *lib
                .get::<FreeStrFn>(b"ssg_bridge_free_str\0")
                .map_err(|e| e.to_string())?;
            let resolve_img_fn: ResolveImgFn = *lib
                .get::<ResolveImgFn>(b"ssg_bridge_resolve_layout_image\0")
                .map_err(|e| e.to_string())?;

            let c_profile = profile_dir.and_then(|s| CString::new(s).ok());
            let c_assets = CString::new(asset_root.to_string_lossy().as_ref())
                .map_err(|e| e.to_string())?;

            let handle = create_fn(
                c_profile.as_ref().map(|c| c.as_ptr()).unwrap_or(ptr::null()),
                c_assets.as_ptr(),
            );
            if handle.is_null() {
                return Err("ssg_bridge_create returned null".to_string());
            }

            Ok(Self {
                _lib: lib,
                handle,
                destroy_fn,
                set_wake_fn,
                send_fn,
                poll_fn,
                free_str_fn,
                resolve_img_fn,
                wake_box: None,
            })
        }
    }

    pub fn set_waker(&mut self, waker: Waker) {
        let boxed = Box::new(waker);
        let ptr = (&*boxed as *const Waker) as *mut c_void;
        unsafe {
            (self.set_wake_fn)(self.handle, Some(wake_trampoline), ptr);
        }
        self.wake_box = Some(boxed);
    }

    pub fn send(&self, json: &str) {
        if let Ok(c) = CString::new(json) {
            unsafe {
                (self.send_fn)(self.handle, c.as_ptr());
            }
        }
    }

    pub fn poll_all(&self) -> Vec<String> {
        let mut msgs = Vec::new();
        loop {
            let mut ptr: *mut c_char = ptr::null_mut();
            let got = unsafe { (self.poll_fn)(self.handle, &mut ptr) };
            if got == 0 || ptr.is_null() {
                break;
            }
            let s = unsafe { CStr::from_ptr(ptr).to_string_lossy().into_owned() };
            unsafe { (self.free_str_fn)(ptr) };
            msgs.push(s);
        }
        msgs
    }

    pub fn resolve_layout_image(&self, image_id: &str) -> Option<String> {
        let c = CString::new(image_id).ok()?;
        let ptr = unsafe { (self.resolve_img_fn)(self.handle, c.as_ptr()) };
        if ptr.is_null() {
            return None;
        }
        let s = unsafe { CStr::from_ptr(ptr).to_string_lossy().into_owned() };
        unsafe { (self.free_str_fn)(ptr) };
        Some(s)
    }
}

impl Drop for EngineBridge {
    fn drop(&mut self) {
        unsafe {
            (self.set_wake_fn)(self.handle, None, ptr::null_mut());
            (self.destroy_fn)(self.handle);
        }
    }
}

fn find_bridge_dll() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("SOUNDSHED_RUNE_BRIDGE") {
        let pb = PathBuf::from(p);
        if pb.exists() {
            return Some(pb);
        }
    }
    let dll_name = if cfg!(target_os = "windows") {
        "soundshed_rune_bridge.dll"
    } else if cfg!(target_os = "macos") {
        "libsoundshed_rune_bridge.dylib"
    } else {
        "libsoundshed_rune_bridge.so"
    };

    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join(dll_name));
        }
    }
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    candidates.push(manifest.join("bridge/build/Release").join(dll_name));
    candidates.push(manifest.join("bridge/build/Debug").join(dll_name));
    candidates.push(PathBuf::from("nano-rune/bridge/build/Release").join(dll_name));
    candidates.push(PathBuf::from(dll_name));

    candidates.into_iter().find(|p| p.exists())
}

use crate::i18n::tr_args;
use libloading::Library;
use rune::Waker;
use std::collections::VecDeque;
use std::ffi::{CStr, CString, c_char, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::{Arc, Mutex};

/// C ABI callback table passed by an external host (e.g. JUCE `RuneUiEditor`) so Rune runs
/// directly on top of the host's `PluginController` while all audio remains in the host.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RuneHostCallbacks {
    pub user_data: *mut c_void,
    pub send_to_engine: Option<extern "C" fn(user_data: *mut c_void, json_utf8: *const c_char)>,
    pub http_request: Option<
        extern "C" fn(
            user_data: *mut c_void,
            request_id: *const c_char,
            method: *const c_char,
            url: *const c_char,
            headers_json: *const c_char,
            body: *const u8,
            body_len: i32,
            as_binary: i32,
        ),
    >,
    pub open_url: Option<extern "C" fn(user_data: *mut c_void, url_utf8: *const c_char)>,
    pub resolve_layout_image: Option<
        extern "C" fn(user_data: *mut c_void, image_id: *const c_char, out_buf: *mut c_char, out_cap: i32) -> i32,
    >,
    pub wake_host: Option<extern "C" fn(user_data: *mut c_void)>,
}

unsafe impl Send for RuneHostCallbacks {}
unsafe impl Sync for RuneHostCallbacks {}

/// Shared liveness gate for embedded host callbacks (`user_data` becomes `None` on destroy).
/// Rune worker threads can outlive the host UI for a brief window; gating every host callback
/// prevents invoking freed host pointers after `rune_ui_destroy`.
pub type HostGate = Arc<Mutex<Option<usize>>>;

/// Transport used when Rune is embedded inside JUCE (`soundshed_nano_rune_ui.dll`).
pub struct EmbeddedHostLink {
    pub callbacks: RuneHostCallbacks,
    pub inbox: Arc<Mutex<VecDeque<String>>>,
    pub host_gate: HostGate,
}

impl EmbeddedHostLink {
    pub fn new(callbacks: RuneHostCallbacks, inbox: Arc<Mutex<VecDeque<String>>>, host_gate: HostGate) -> Self {
        Self {
            callbacks,
            inbox,
            host_gate,
        }
    }

    fn with_user_data<R>(&self, f: impl FnOnce(*mut c_void) -> R) -> Option<R> {
        let guard = self.host_gate.lock().unwrap_or_else(|e| e.into_inner());
        let ud = (*guard)? as *mut c_void;
        Some(f(ud))
    }

    pub fn send(&self, json: &str) {
        if let (Some(f), Ok(c)) = (self.callbacks.send_to_engine, CString::new(json)) {
            let _ = self.with_user_data(|ud| f(ud, c.as_ptr()));
        }
    }

    pub fn poll_all(&self) -> Vec<String> {
        let mut q = self.inbox.lock().unwrap_or_else(|e| e.into_inner());
        q.drain(..).collect()
    }

    pub fn resolve_layout_image(&self, image_id: &str) -> Option<String> {
        let f = self.callbacks.resolve_layout_image?;
        let c = CString::new(image_id).ok()?;
        let mut buf = vec![0u8; 1024];
        let n = self.with_user_data(|ud| f(ud, c.as_ptr(), buf.as_mut_ptr() as *mut c_char, buf.len() as i32))?;

        if n <= 0 {
            return None;
        }

        // If the host returned the required byte length >= buffer capacity, resize and retry once
        // so long paths are never silently truncated.
        if (n as usize) >= buf.len() {
            let needed = (n as usize).saturating_add(1).min(64 * 1024);
            buf.resize(needed, 0);
            let n2 = self.with_user_data(|ud| f(ud, c.as_ptr(), buf.as_mut_ptr() as *mut c_char, buf.len() as i32))?;

            if n2 <= 0 {
                return None;
            }
        }

        let s = CStr::from_bytes_until_nul(&buf).ok()?.to_string_lossy().into_owned();

        if s.is_empty() { None } else { Some(s) }
    }

    pub fn http_request(
        &self,
        request_id: &str,
        method: &str,
        url: &str,
        headers_json: &str,
        body: &[u8],
        as_binary: bool,
    ) {
        let Some(f) = self.callbacks.http_request else { return };
        let Ok(body_len) = i32::try_from(body.len()) else {
            return;
        };
        let (Ok(c_id), Ok(c_method), Ok(c_url), Ok(c_hdr)) = (
            CString::new(request_id),
            CString::new(method),
            CString::new(url),
            CString::new(headers_json),
        ) else {
            return;
        };
        let b_ptr = if body.is_empty() { ptr::null() } else { body.as_ptr() };
        let _ = self.with_user_data(|ud| {
            f(
                ud,
                c_id.as_ptr(),
                c_method.as_ptr(),
                c_url.as_ptr(),
                c_hdr.as_ptr(),
                b_ptr,
                body_len,
                if as_binary { 1 } else { 0 },
            );
        });
    }

    pub fn open_url(&self, url: &str) {
        if let (Some(f), Ok(c)) = (self.callbacks.open_url, CString::new(url)) {
            let _ = self.with_user_data(|ud| f(ud, c.as_ptr()));
        }
    }
}

/// Unified transport for `ProtocolClient`: either the standalone bridge DLL or an embedded host.
pub enum EngineTransport {
    Standalone(EngineBridge),
    Embedded(EmbeddedHostLink),
}

impl EngineTransport {
    pub fn set_waker(&mut self, waker: Waker) {
        if let Self::Standalone(b) = self {
            b.set_waker(waker);
        }
    }

    pub fn send(&self, json: &str) {
        match self {
            Self::Standalone(b) => b.send(json),
            Self::Embedded(h) => h.send(json),
        }
    }

    pub fn poll_all(&self) -> Vec<String> {
        match self {
            Self::Standalone(b) => b.poll_all(),
            Self::Embedded(h) => h.poll_all(),
        }
    }

    pub fn resolve_layout_image(&self, image_id: &str) -> Option<String> {
        match self {
            Self::Standalone(b) => b.resolve_layout_image(image_id),
            Self::Embedded(h) => h.resolve_layout_image(image_id),
        }
    }

    pub fn http_request(
        &self,
        request_id: &str,
        method: &str,
        url: &str,
        headers_json: &str,
        body: &[u8],
        as_binary: bool,
    ) {
        match self {
            Self::Standalone(b) => b.http_request(request_id, method, url, headers_json, body, as_binary),
            Self::Embedded(h) => h.http_request(request_id, method, url, headers_json, body, as_binary),
        }
    }

    pub fn open_url(&self, url: &str) {
        match self {
            Self::Standalone(b) => b.open_url(url),
            Self::Embedded(h) => h.open_url(url),
        }
    }

    pub fn set_youtube_player(&self, url: &str, x: f32, y: f32, w: f32, h: f32, visible: bool) {
        match self {
            Self::Standalone(b) => b.set_youtube_player(url, x, y, w, h, visible),
            Self::Embedded(host) => {
                let payload = serde_json::json!({
                    "type": "runeYouTubePlayer",
                    "url": url,
                    "x": x,
                    "y": y,
                    "w": w,
                    "h": h,
                    "visible": visible,
                });
                host.send(&payload.to_string());
            }
        }
    }
}

type SsgWakeCallback = extern "C" fn(*mut c_void);
type CreateFn = unsafe extern "C" fn(*const c_char, *const c_char) -> *mut c_void;
type DestroyFn = unsafe extern "C" fn(*mut c_void);
type SetWakeFn = unsafe extern "C" fn(*mut c_void, Option<SsgWakeCallback>, *mut c_void);
type SendFn = unsafe extern "C" fn(*mut c_void, *const c_char);
type PollFn = unsafe extern "C" fn(*mut c_void, *mut *mut c_char) -> i32;
type FreeStrFn = unsafe extern "C" fn(*mut c_char);
type ResolveImgFn = unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_char;
type HttpReqFn = unsafe extern "C" fn(
    *mut c_void,
    *const c_char,
    *const c_char,
    *const c_char,
    *const c_char,
    *const c_char,
    i32,
    i32,
);
type OpenUrlFn = unsafe extern "C" fn(*const c_char);
type YouTubePlayerFn = unsafe extern "C" fn(*mut c_void, *const c_char, f32, f32, f32, f32, i32);

extern "C" fn wake_trampoline(user_data: *mut c_void) {
    if user_data.is_null() {
        return;
    }

    let _ = catch_unwind(AssertUnwindSafe(|| {
        let waker = unsafe { &*(user_data as *const Waker) };
        waker();
    }));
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
    http_req_fn: Option<HttpReqFn>,
    open_url_fn: Option<OpenUrlFn>,
    youtube_player_fn: Option<YouTubePlayerFn>,
    /// Owned raw pointer from `Box::into_raw`, so the address & provenance remain stable across
    /// calls until cleared in C++ and reclaimed with `Box::from_raw`.
    wake_ptr: *mut Waker,
}

impl EngineBridge {
    pub fn load(profile_dir: Option<&str>, asset_root: &Path) -> Result<Self, String> {
        let dll_path = find_bridge_dll().ok_or_else(|| "soundshed_rune_bridge library not found".to_string())?;
        unsafe {
            let lib = Library::new(&dll_path)
                .map_err(|e| tr_args("app.failedToLoad", &[("dllPath", &dll_path.display()), ("value", &e)]))?;
            let create_fn: CreateFn = *lib.get::<CreateFn>(b"ssg_bridge_create\0").map_err(|e| e.to_string())?;
            let destroy_fn: DestroyFn = *lib
                .get::<DestroyFn>(b"ssg_bridge_destroy\0")
                .map_err(|e| e.to_string())?;
            let set_wake_fn: SetWakeFn = *lib
                .get::<SetWakeFn>(b"ssg_bridge_set_wake_callback\0")
                .map_err(|e| e.to_string())?;
            let send_fn: SendFn = *lib.get::<SendFn>(b"ssg_bridge_send\0").map_err(|e| e.to_string())?;
            let poll_fn: PollFn = *lib.get::<PollFn>(b"ssg_bridge_poll\0").map_err(|e| e.to_string())?;
            let free_str_fn: FreeStrFn = *lib
                .get::<FreeStrFn>(b"ssg_bridge_free_str\0")
                .map_err(|e| e.to_string())?;
            let resolve_img_fn: ResolveImgFn = *lib
                .get::<ResolveImgFn>(b"ssg_bridge_resolve_layout_image\0")
                .map_err(|e| e.to_string())?;
            let http_req_fn = lib.get::<HttpReqFn>(b"ssg_bridge_http_request\0").ok().map(|f| *f);
            let open_url_fn = lib.get::<OpenUrlFn>(b"ssg_bridge_open_url\0").ok().map(|f| *f);
            let youtube_player_fn = lib
                .get::<YouTubePlayerFn>(b"ssg_bridge_youtube_player\0")
                .ok()
                .map(|f| *f);

            let c_profile = profile_dir.and_then(|s| CString::new(s).ok());
            let c_assets = CString::new(asset_root.to_string_lossy().as_ref()).map_err(|e| e.to_string())?;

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
                http_req_fn,
                open_url_fn,
                youtube_player_fn,
                wake_ptr: ptr::null_mut(),
            })
        }
    }

    pub fn set_waker(&mut self, waker: Waker) {
        let new_ptr = Box::into_raw(Box::new(waker));
        unsafe {
            (self.set_wake_fn)(self.handle, Some(wake_trampoline), new_ptr as *mut c_void);
        }
        let old = std::mem::replace(&mut self.wake_ptr, new_ptr);

        if !old.is_null() {
            // C++ holds `mWakeCbMutex` across callback invocation, so `set_wake_fn` has already
            // serialized past any in-flight call using `old`.
            unsafe {
                drop(Box::from_raw(old));
            }
        }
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

    pub fn http_request(
        &self,
        request_id: &str,
        method: &str,
        url: &str,
        headers_json: &str,
        body: &[u8],
        as_binary: bool,
    ) {
        let Some(f) = self.http_req_fn else { return };
        let Ok(body_len) = i32::try_from(body.len()) else {
            return;
        };
        let (Ok(c_id), Ok(c_method), Ok(c_url), Ok(c_hdr)) = (
            CString::new(request_id),
            CString::new(method),
            CString::new(url),
            CString::new(headers_json),
        ) else {
            return;
        };
        let b_ptr = if body.is_empty() {
            ptr::null()
        } else {
            body.as_ptr() as *const c_char
        };
        unsafe {
            f(
                self.handle,
                c_id.as_ptr(),
                c_method.as_ptr(),
                c_url.as_ptr(),
                c_hdr.as_ptr(),
                b_ptr,
                body_len,
                if as_binary { 1 } else { 0 },
            );
        }
    }

    pub fn open_url(&self, url: &str) {
        if let (Some(f), Ok(c)) = (self.open_url_fn, CString::new(url)) {
            unsafe {
                f(c.as_ptr());
            }
        }
    }

    pub fn set_youtube_player(&self, url: &str, x: f32, y: f32, w: f32, h: f32, visible: bool) {
        if let (Some(f), Ok(c)) = (self.youtube_player_fn, CString::new(url)) {
            unsafe {
                f(self.handle, c.as_ptr(), x, y, w, h, if visible { 1 } else { 0 });
            }
        }
    }
}

impl Drop for EngineBridge {
    fn drop(&mut self) {
        unsafe {
            (self.set_wake_fn)(self.handle, None, ptr::null_mut());
            (self.destroy_fn)(self.handle);

            if !self.wake_ptr.is_null() {
                drop(Box::from_raw(self.wake_ptr));
                self.wake_ptr = ptr::null_mut();
            }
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

    // An Android app loads its libraries from inside the APK, by name: there is no file to look for.
    if cfg!(target_os = "android") {
        return Some(PathBuf::from("libsoundshed_rune_bridge.so"));
    }

    let dll_name = if cfg!(target_os = "windows") {
        "soundshed_rune_bridge.dll"
    } else if cfg!(target_vendor = "apple") {
        // macOS and iOS alike (on iOS, target_os is "ios", not "macos").
        "libsoundshed_rune_bridge.dylib"
    } else {
        "libsoundshed_rune_bridge.so"
    };

    let mut candidates = Vec::new();

    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        candidates.push(dir.join(dll_name));
        // An iOS app bundle (nano-rune/ios/build.sh) keeps the bridge in Frameworks/.
        candidates.push(dir.join("Frameworks").join(dll_name));
    }

    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    candidates.push(manifest.join("bridge/build/Release").join(dll_name));
    candidates.push(manifest.join("bridge/build/Debug").join(dll_name));
    candidates.push(PathBuf::from("nano-rune/bridge/build/Release").join(dll_name));
    candidates.push(PathBuf::from(dll_name));

    candidates.into_iter().find(|p| p.exists())
}

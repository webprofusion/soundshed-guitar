//! Windows desktop GPU prewarm helper for `embed_ffi::rune_ui_prewarm`.

#![allow(unsafe_code)]

use rune::AppSpec;
use rune::Waker;
use rune::embed::LayerHost;
use rune::raw_window_handle::{RawDisplayHandle, RawWindowHandle, Win32WindowHandle, WindowsDisplayHandle};
use std::ffi::c_void;
use std::num::NonZeroIsize;
use std::ptr;
use std::sync::Arc;

pub(crate) fn prewarm_windows_desktop_gpu() -> bool {
    type Hwnd = *mut c_void;
    type Hinstance = *mut c_void;
    type WndProc = unsafe extern "system" fn(Hwnd, u32, usize, isize) -> isize;

    const WS_POPUP: u32 = 0x8000_0000;
    const GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS: u32 = 0x0000_0004;
    const GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT: u32 = 0x0000_0002;

    #[repr(C)]
    struct WndClassW {
        style: u32,
        lpfn_wnd_proc: WndProc,
        cb_cls_extra: i32,
        cb_wnd_extra: i32,
        h_instance: Hinstance,
        h_icon: *mut c_void,
        h_cursor: *mut c_void,
        hbr_background: *mut c_void,
        lpsz_menu_name: *const u16,
        lpsz_class_name: *const u16,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleW(lp_module_name: *const u16) -> Hinstance;
        fn GetModuleHandleExW(dw_flags: u32, lp_module_name: *const c_void, ph_module: *mut Hinstance) -> i32;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn DefWindowProcW(hwnd: Hwnd, msg: u32, wparam: usize, lparam: isize) -> isize;
        fn RegisterClassW(wc: *const WndClassW) -> u16;
        fn UnregisterClassW(lp_class_name: *const u16, h_instance: Hinstance) -> i32;
        fn CreateWindowExW(
            ex_style: u32,
            class_name: *const u16,
            window_name: *const u16,
            style: u32,
            x: i32,
            y: i32,
            width: i32,
            height: i32,
            parent: Hwnd,
            menu: *mut c_void,
            instance: Hinstance,
            param: *mut c_void,
        ) -> Hwnd;
        fn DestroyWindow(hwnd: Hwnd) -> i32;
    }

    // Populate `rune`'s process-wide `DESKTOP_SHARED_GPU` and warm the DX12 shader driver cache
    // using a tiny hidden window owned and destroyed on this prewarm thread.
    let title: [u16; 1] = [0];
    let mut warmed = false;

    unsafe {
        let mut hinst: Hinstance = ptr::null_mut();

        if GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            prewarm_windows_desktop_gpu as *const c_void,
            &mut hinst,
        ) == 0
            || hinst.is_null()
        {
            hinst = GetModuleHandleW(ptr::null());
        }

        let class_name: Vec<u16> = format!("SoundshedRunePrewarmHost_{:x}\0", hinst as usize)
            .encode_utf16()
            .collect();
        let wc = WndClassW {
            style: 0,
            lpfn_wnd_proc: DefWindowProcW,
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance: hinst,
            h_icon: ptr::null_mut(),
            h_cursor: ptr::null_mut(),
            hbr_background: ptr::null_mut(),
            lpsz_menu_name: ptr::null(),
            lpsz_class_name: class_name.as_ptr(),
        };
        let registered = RegisterClassW(&wc) != 0;

        // WS_POPUP (hidden — no WS_VISIBLE) off-screen 16x16 window.
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            0,
            0,
            16,
            16,
            ptr::null_mut(),
            ptr::null_mut(),
            hinst,
            ptr::null_mut(),
        );

        if !hwnd.is_null() {
            let spec = AppSpec::<()> {
                title: "Prewarm",
                size: (16.0, 16.0),
                min_size: None,
                init: || (),
                view: |_, _| rune::el(),
                fonts: &[],
                families: ("Inter", "ui-monospace"),
                setup: None,
                poll: None,
                on_key: None,
                scenes: &[],
            };

            if let Some(non_zero) = NonZeroIsize::new(hwnd as isize) {
                let mut handle = Win32WindowHandle::new(non_zero);
                handle.hinstance = NonZeroIsize::new(hinst as isize);
                let wake: Waker = Arc::new(|| {});

                if let Ok(mut host) = LayerHost::from_window_handle(
                    RawDisplayHandle::Windows(WindowsDisplayHandle::new()),
                    RawWindowHandle::Win32(handle),
                    &spec,
                    (),
                    (16.0, 16.0),
                    1.0,
                    true,
                    wake,
                ) {
                    host.detach_surface();
                    drop(host);
                    warmed = true;
                }
            }

            DestroyWindow(hwnd);
        }

        if registered {
            UnregisterClassW(class_name.as_ptr(), hinst);
        }
    }

    warmed
}

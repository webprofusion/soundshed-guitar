#pragma once

// Shared C ABI contract between the Rust `soundshed_nano_rune_ui` embedded library
// (`nano-rune/src/embed_ffi.rs` + `bridge.rs`) and C++ hosts (`juce/source/RuneUiEditor.cpp`).
// Any signature change here must be mirrored in `embed_ffi.rs` and bump `RUNE_UI_ABI_VERSION`.

#include <stdint.h>

#ifdef __cplusplus
extern "C"
{
#endif

#define RUNE_UI_ABI_VERSION 2u

typedef struct RuneHostCallbacksC
{
    void* user_data;
    void (*send_to_engine)(void* user_data, const char* json_utf8);
    void (*http_request)(void* user_data, const char* request_id, const char* method, const char* url,
                         const char* headers_json, const uint8_t* body, int32_t body_len, int32_t as_binary);
    void (*open_url)(void* user_data, const char* url_utf8);
    int32_t (*resolve_layout_image)(void* user_data, const char* image_id, char* out_buf, int32_t out_cap);
    void (*wake_host)(void* user_data);
} RuneHostCallbacksC;

typedef uint32_t (*RuneUiFnAbiVersion)(void);
typedef void (*RuneUiFnPrewarm)(void);
// Windows: an HWND and the module's HINSTANCE. macOS: a CAMetalLayer* and null.
// Linux: an X11 Window and its Display*.
typedef void* (*RuneUiFnCreate)(void* window, void* display, float w, float h, float scale, const char* asset_root,
                                const RuneHostCallbacksC* callbacks);
typedef void (*RuneUiFnDestroy)(void* inst);
typedef void (*RuneUiFnPushMessage)(void* inst, const char* json_utf8);
typedef void (*RuneUiFnResize)(void* inst, float w, float h, float scale);
typedef void (*RuneUiFnSetOrigin)(void* inst, int32_t x, int32_t y);
// Bit 0: drew. Bit 1: animating. Bit 2: the GPU was lost, and Rune cannot draw again in this process.
typedef uint32_t (*RuneUiFnFrame)(void* inst);
typedef double (*RuneUiFnWakeAfter)(const void* inst);
typedef void (*RuneUiFnPointerMove)(void* inst, float x, float y);
typedef void (*RuneUiFnPointerButton)(void* inst, float x, float y, uint8_t button, uint8_t down);
typedef void (*RuneUiFnPointerLeave)(void* inst);
typedef void (*RuneUiFnPointerCancel)(void* inst);
typedef void (*RuneUiFnWheel)(void* inst, float x, float y, float dx, float dy, uint8_t mods);
typedef void (*RuneUiFnKey)(void* inst, uint32_t vk, uint8_t mods, uint8_t down, uint8_t repeat);
typedef void (*RuneUiFnChar)(void* inst, uint32_t utf16, uint8_t mods);
typedef uint8_t (*RuneUiFnTakesKey)(void* inst, uint32_t vk, uint8_t mods, uint32_t typed);
typedef void (*RuneUiFnFocus)(void* inst, uint8_t focused);
typedef uint32_t (*RuneUiFnGetCursor)(void* inst);

#ifdef __cplusplus
}
#endif

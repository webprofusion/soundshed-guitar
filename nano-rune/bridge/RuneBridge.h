#pragma once

#include <stdint.h>

#ifdef _WIN32
    #ifdef SOUNDSHED_RUNE_BRIDGE_EXPORTS
        #define SSG_BRIDGE_API __declspec(dllexport)
    #else
        #define SSG_BRIDGE_API __declspec(dllimport)
    #endif
#else
    #define SSG_BRIDGE_API __attribute__((visibility("default")))
#endif

#ifdef __cplusplus
extern "C"
{
#endif

typedef struct SsgRuneBridge SsgRuneBridge;
typedef void (*SsgWakeCallback)(void* user_data);

/// Returns the ABI version of the Rune bridge C API.
SSG_BRIDGE_API uint32_t ssg_bridge_abi_version(void);

/// Creates a headless PluginController engine thread.
/// `profile_dir`: optional isolated profile root (null/empty uses the default Soundshed profile).
/// `asset_root`: path to the `core/ui` (or packaged resources) directory.
SSG_BRIDGE_API SsgRuneBridge* ssg_bridge_create(const char* profile_dir, const char* asset_root);

/// Stops the engine thread and frees all resources.
SSG_BRIDGE_API void ssg_bridge_destroy(SsgRuneBridge* bridge);

/// Registers a callback invoked from the engine thread whenever an outgoing UI message arrives.
SSG_BRIDGE_API void ssg_bridge_set_wake_callback(SsgRuneBridge* bridge, SsgWakeCallback cb, void* user_data);

/// Sends a JSON protocol message from the UI to PluginController::HandleUIMessage.
SSG_BRIDGE_API void ssg_bridge_send(SsgRuneBridge* bridge, const char* json_utf8);

/// Pops the next queued JSON message from the engine.
/// Returns 1 if a message was returned in `*out_json_utf8` (caller must free via `ssg_bridge_free_str`),
/// or 0 if the queue is empty.
SSG_BRIDGE_API int32_t ssg_bridge_poll(SsgRuneBridge* bridge, char** out_json_utf8);

/// Frees a string returned by `ssg_bridge_poll` or `ssg_bridge_resolve_layout_image`.
SSG_BRIDGE_API void ssg_bridge_free_str(char* ptr);

/// Resolves a custom layout image ID to an absolute UTF-8 file path (or null if not found).
SSG_BRIDGE_API char* ssg_bridge_resolve_layout_image(SsgRuneBridge* bridge, const char* image_id);

/// Fires a non-blocking HTTP request on the bridge's HttpWorkers pool.
/// When finished, posts a `{"type":"runeHttpResponse", ...}` message to the UI outbox and wakes the UI.
/// `headers_json`: optional JSON object of `{"Header": "Value"}` pairs (or null/empty).
/// `body`: optional request body bytes (or null if `body_len == 0`).
/// `as_binary`: if non-zero, encodes response body as `bodyBase64`; otherwise returns UTF-8 `bodyText`.
SSG_BRIDGE_API void ssg_bridge_http_request(SsgRuneBridge* bridge, const char* request_id, const char* method,
                                            const char* url, const char* headers_json, const char* body,
                                            int32_t body_len, int32_t as_binary);

/// Opens an external http/https URL in the user's default browser.
SSG_BRIDGE_API void ssg_bridge_open_url(const char* url_utf8);

/// Synchronises the native in-app YouTube WebView2 player overlay (bounds in logical window coords).
/// Pass empty `url_utf8` to stop & close playback; pass `visible = 0` to hide while keeping audio alive.
SSG_BRIDGE_API void ssg_bridge_youtube_player(SsgRuneBridge* bridge, const char* url_utf8, float x, float y, float w,
                                              float h, int32_t visible);

#ifdef __cplusplus
}
#endif

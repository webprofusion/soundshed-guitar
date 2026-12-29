# ── Soundshed Nano Q ────────────────────────────────────────────────────────────
# The native UI for Soundshed Guitar's engine (core/) and client library (core/src/uiclient),
# hosted by Cycfi's QPlug and drawn with Cycfi's Elements, with no JUCE. A separate app: it
# installs beside Soundshed Guitar (own plugin id, own name) and shares its profile folder.
#
# Configure and build from a shell with the MSVC environment loaded (QPlug wants Ninja):
#   cmake -S nanoq -B nanoq/build -G Ninja -DCMAKE_BUILD_TYPE=Release
#   cmake --build nanoq/build
# See docs/plans/nano-q.md.
#
# iOS and iPadOS: the Xcode generator with -DCMAKE_SYSTEM_NAME=iOS, through nanoq/ios/build.sh,
# which builds the app in nanoq/ios/cmake/NanoQIos.cmake instead of the plugin formats. See
# docs/plans/nano-q-ios.md.
#
# Android: Gradle (nanoq/android) configures this with the NDK's toolchain, and it builds the
# app's library in nanoq/android/cmake/NanoQAndroid.cmake instead of the plugin formats. See
# docs/plans/nano-q-android.md.

cmake_minimum_required(VERSION 3.22)

# Before project(). macOS: Artist needs std::filesystem, from 10.15, and its prebuilt bundles target
# 11.0. iOS: 15.0, as Soundshed Guitar Nano (docs/ios-build.md); a legacy build passes 12.0.
if(CMAKE_SYSTEM_NAME STREQUAL "iOS")
    set(CMAKE_OSX_DEPLOYMENT_TARGET "15.0" CACHE STRING "Minimum iOS version")
else()
    set(CMAKE_OSX_DEPLOYMENT_TARGET "11.0" CACHE STRING "Minimum macOS version")
endif()

project(SoundshedNanoQ VERSION 1.7.0 LANGUAGES C CXX)

# Objective-C++ before the engine is added: the native UIs' shared HTTP (core/src/net) uses
# NSURLSession on Apple platforms, and core picks its transport by the languages enabled.
if(APPLE)
    enable_language(OBJCXX)
endif()

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)
set(CMAKE_POSITION_INDEPENDENT_CODE ON)
set(CMAKE_POLICY_DEFAULT_CMP0091 NEW)
set(CMAKE_MSVC_RUNTIME_LIBRARY "MultiThreaded$<$<CONFIG:Debug>:Debug>")

# Plain char is unsigned on Linux arm64, and WDL (in the resampler) refuses to compile unless it is
# signed. As Soundshed Guitar's build (juce/CMakeLists.txt): a no-op on x86_64 Linux.
if(CMAKE_SYSTEM_NAME MATCHES "^(Linux|Android)$")
    add_compile_options($<$<COMPILE_LANG_AND_ID:CXX,GNU,Clang>:-fsigned-char>
                        $<$<COMPILE_LANG_AND_ID:C,GNU,Clang>:-fsigned-char>)
endif()

include(FetchContent)

# The build variant nanoq/build.cmd configured this tree for (x64-avx2, x64-avx, x64-sse2,
# x86-sse3, arm64): it sets the compiler environment and GUITARFX_CORE_SIMD_LEVEL. Checked here
# against the compiler CMake found, so a tree configured from the wrong MSVC environment (a
# 64-bit prompt for x86-sse3, say) stops now instead of building the wrong thing.
set(NANOQ_BUILD_VARIANT "" CACHE STRING "Nano Q build variant (set by nanoq/build.cmd)")
if(MSVC AND NANOQ_BUILD_VARIANT)
    string(TOLOWER "${MSVC_CXX_ARCHITECTURE_ID}" _nanoq_msvc_arch)
    string(REGEX REPLACE "-.*$" "" _nanoq_variant_arch "${NANOQ_BUILD_VARIANT}")
    if(NOT _nanoq_msvc_arch STREQUAL _nanoq_variant_arch)
        message(FATAL_ERROR "Nano Q variant ${NANOQ_BUILD_VARIANT} wants an ${_nanoq_variant_arch} compiler, "
                            "but this one targets ${_nanoq_msvc_arch}. Build it with nanoq/build.cmd --variant "
                            "${NANOQ_BUILD_VARIANT}, which loads the matching MSVC environment.")
    endif()
    message(STATUS "Nano Q build variant: ${NANOQ_BUILD_VARIANT}")
endif()

if(CMAKE_SYSTEM_NAME STREQUAL "iOS")
    set(NANOQ_IOS ON)
else()
    set(NANOQ_IOS OFF)
endif()
if(ANDROID)
    set(NANOQ_ANDROID ON)
else()
    set(NANOQ_ANDROID OFF)
endif()

# ── Q, with QPlug and Elements ──────────────────────────────────────────────────
# Pinned to a commit, like every fetched dependency in this repo (tools/check-dependency-pins.mjs).
set(Q_BUILD_PLUG ON CACHE BOOL "" FORCE)
set(Q_BUILD_EXAMPLES OFF CACHE BOOL "" FORCE)
set(Q_BUILD_TEST OFF CACHE BOOL "" FORCE)
# Q's IO library is built only for the RtAudio it fetches, which clap-wrapper's standalone takes;
# nothing here links it. So libremidi's two WinRT backends can only cost: each configure they run
# C++/WinRT over the whole SDK, from a package unpacked once, and if that folder is lost the full
# build stops for good on a missing Microsoft.Windows.Devices.Midi2.h. WinMM stays.
if(WIN32)
    set(LIBREMIDI_NO_WINMIDI ON CACHE BOOL "" FORCE)
    set(LIBREMIDI_NO_WINUWP ON CACHE BOOL "" FORCE)
endif()

# iOS: the libraries are patched for UIKit (nanoq/ios/patches, applied by nanoq/ios/cmake/
# ApplyPatch.cmake), and Q's IO library is left out: RtAudio and libremidi have no iOS backend,
# and the app plays through RemoteIO instead. A desktop build fetches them as published.
set(_nanoq_q_patch)
if(NANOQ_IOS)
    set(Q_BUILD_IO OFF CACHE BOOL "" FORCE)
    set(_nanoq_q_patch PATCH_COMMAND ${CMAKE_COMMAND}
        -DPATCH=${CMAKE_CURRENT_SOURCE_DIR}/ios/patches/q.patch
        -P ${CMAKE_CURRENT_SOURCE_DIR}/ios/cmake/ApplyPatch.cmake)
endif()
# Android, likewise: no plugin formats, no clap-wrapper, no pkg-config, and no IO library (RtAudio
# has no Android backend; the app plays through Oboe). nanoq/android/patches/q.patch.
if(NANOQ_ANDROID)
    set(Q_BUILD_IO OFF CACHE BOOL "" FORCE)
    set(_nanoq_q_patch PATCH_COMMAND ${CMAKE_COMMAND}
        -DPATCH=${CMAKE_CURRENT_SOURCE_DIR}/android/patches/q.patch
        -P ${CMAKE_CURRENT_SOURCE_DIR}/ios/cmake/ApplyPatch.cmake)
endif()
# RtAudio is Q's to fetch (q_io/CMakeLists.txt), at the same tag; declared here first, as
# Elements is below, to patch it. patches/rtaudio-stop-timeouts.patch: stopping an ASIO stream
# waited without limit for the driver's callback to drain it, and the WASAPI thread waited without
# limit for its device's events, so a driver that never called back (one that failed to start)
# hung the UI thread for good when the driver or device was changed. Each wait is now bounded.
if(NOT NANOQ_IOS AND NOT NANOQ_ANDROID)
    FetchContent_Declare(rtaudio
        GIT_REPOSITORY https://github.com/thestk/rtaudio.git
        GIT_TAG 6.0.1
        PATCH_COMMAND ${CMAKE_COMMAND}
            -DPATCH=${CMAKE_CURRENT_SOURCE_DIR}/patches/rtaudio-stop-timeouts.patch
            -P ${CMAKE_CURRENT_SOURCE_DIR}/ios/cmake/ApplyPatch.cmake)
endif()

FetchContent_Declare(q
    GIT_REPOSITORY https://github.com/cycfi/q.git
    GIT_TAG efe26114f39e4a78bd67c1456a25487d356fb910 # v1.5.4
    ${_nanoq_q_patch})

# Elements is Q's to fetch (q_plug/CMakeLists.txt). Nano Q declares it first, with the same
# options, to patch it: the first declaration of a name is the one FetchContent uses. Q v1.5.4
# pins Elements' q-v1.5.3 branch; Nano Q takes Elements' own release instead, v1.0.2, for the
# fixes since (among them quill's idle sleep, which at 500 ns took ~60% of a core on macOS).
# Every build takes patches/elements-input-redraws.patch: a click no longer redraws the whole
# window, nor a press over a scroller's content the whole scrolled area (on iOS, where Quartz
# draws on the CPU, each tap cost two whole-window draws). And patches/elements-macos-tick.patch:
# 1.0 polls a macOS view every 1 ms instead of 10, which cost ~6% of a core with the window idle.
# And patches/elements-x11-present.patch: on X11 Cairo draws in this process, not through the
# server, and invalidated areas repaint apart, not as one box around them all.
# patches/elements-x11-skia.patch does the same for Skia on X11 (NANOQ_LINUX_SKIA).
# patches/elements-skia-image-cache.patch: Artist's Skia backend copied an image's pixels into a
# new SkImage on every draw, which the GPU then uploaded (and made mipmaps for) every time; on the
# iPad mini 2 that was about 60% of recording a redraw. Each image now keeps one SkImage that
# shares its pixels. patches/elements-skia-fast-shadows.patch, on top of it: a shadow under a
# filled rectangle, rounded rectangle or oval is drawn as that shape blurred by a mask filter,
# which Skia's GPU backends blur analytically, instead of through a drop-shadow image filter, a
# layer blurred in passes; on the iPad mini 2 that halved the main thread's time for a redraw.
# patches/elements-text-box-caret-lifetime.patch: a text box's caret blinks on a 500 ms timer that
# held the box by `this`; a box in a dialog closed within that time (the effect picker's search)
# was written to after it was freed, which corrupted the heap (found with ASan, stress-ui.ps1).
# patches/elements-text-box-mask.patch: a masked text box (the Tone3000 API key) lays out one
# bullet per character, so its caret and selection line up with what it shows, and keeps its text
# out of the clipboard, as the web UI's password field.
# An iOS build takes Artist's patch too.
set(_nanoq_elements_patch PATCH_COMMAND ${CMAKE_COMMAND}
    -DPATCH=${CMAKE_CURRENT_SOURCE_DIR}/patches/elements-input-redraws.patch
    -P ${CMAKE_CURRENT_SOURCE_DIR}/ios/cmake/ApplyPatch.cmake
    COMMAND ${CMAKE_COMMAND}
    -DPATCH=${CMAKE_CURRENT_SOURCE_DIR}/patches/elements-macos-tick.patch
    -P ${CMAKE_CURRENT_SOURCE_DIR}/ios/cmake/ApplyPatch.cmake
    COMMAND ${CMAKE_COMMAND}
    -DPATCH=${CMAKE_CURRENT_SOURCE_DIR}/patches/elements-x11-present.patch
    -P ${CMAKE_CURRENT_SOURCE_DIR}/ios/cmake/ApplyPatch.cmake
    COMMAND ${CMAKE_COMMAND}
    -DPATCH=${CMAKE_CURRENT_SOURCE_DIR}/patches/elements-x11-skia.patch
    -P ${CMAKE_CURRENT_SOURCE_DIR}/ios/cmake/ApplyPatch.cmake
    COMMAND ${CMAKE_COMMAND}
    -DPATCH=${CMAKE_CURRENT_SOURCE_DIR}/patches/elements-skia-image-cache.patch
    -P ${CMAKE_CURRENT_SOURCE_DIR}/ios/cmake/ApplyPatch.cmake
    COMMAND ${CMAKE_COMMAND}
    -DPATCH=${CMAKE_CURRENT_SOURCE_DIR}/patches/elements-skia-fast-shadows.patch
    -P ${CMAKE_CURRENT_SOURCE_DIR}/ios/cmake/ApplyPatch.cmake
    COMMAND ${CMAKE_COMMAND}
    -DPATCH=${CMAKE_CURRENT_SOURCE_DIR}/patches/elements-text-box-caret-lifetime.patch
    -P ${CMAKE_CURRENT_SOURCE_DIR}/ios/cmake/ApplyPatch.cmake
    COMMAND ${CMAKE_COMMAND}
    -DPATCH=${CMAKE_CURRENT_SOURCE_DIR}/patches/elements-text-box-mask.patch
    -P ${CMAKE_CURRENT_SOURCE_DIR}/ios/cmake/ApplyPatch.cmake)
if(NANOQ_IOS)
    # elements-log-clock.patch: Elements' quill loggers stamp messages with quill's TSC, which
    # on arm64 reads cntvct_el0; iOS 12 traps that (SIGILL at launch), so iOS takes the system
    # clock.
    list(APPEND _nanoq_elements_patch COMMAND ${CMAKE_COMMAND}
        -DPATCH=${CMAKE_CURRENT_SOURCE_DIR}/ios/patches/elements.patch
        -P ${CMAKE_CURRENT_SOURCE_DIR}/ios/cmake/ApplyPatch.cmake
        COMMAND ${CMAKE_COMMAND}
        -DPATCH=${CMAKE_CURRENT_SOURCE_DIR}/ios/patches/elements-log-clock.patch
        -P ${CMAKE_CURRENT_SOURCE_DIR}/ios/cmake/ApplyPatch.cmake)
endif()
# Android: Artist's Skia backend finds Skia's Android build, and loads the app's own fonts by
# file instead of through fontconfig, which Android does not have.
if(NANOQ_ANDROID)
    list(APPEND _nanoq_elements_patch COMMAND ${CMAKE_COMMAND}
        -DPATCH=${CMAKE_CURRENT_SOURCE_DIR}/android/patches/elements.patch
        -P ${CMAKE_CURRENT_SOURCE_DIR}/ios/cmake/ApplyPatch.cmake)
endif()
FetchContent_Declare(cycfi_elements
    GIT_REPOSITORY https://github.com/cycfi/elements.git
    GIT_TAG fa180799a4c80d4cd70850c700df766f62917de7 # v1.0.2
    GIT_SUBMODULES lib/artist
    GIT_SUBMODULES_RECURSE OFF
    SOURCE_SUBDIR do-not-add
    ${_nanoq_elements_patch})

if(NANOQ_IOS)
    # As Soundshed Guitar's iOS build (juce/CMakeLists.txt): Wasmtime has no iOS C API bundle and
    # iOS allows no JIT, and the SIMD level matters only to the x86_64 Simulator.
    set(GUITARFX_CORE_ENABLE_WASM_EFFECTS OFF CACHE BOOL "" FORCE)
    set(GUITARFX_CORE_SIMD_LEVEL "sse2" CACHE STRING "" FORCE)
    # Below iOS 13 (ios/build.sh legacy): std::filesystem built into the app. Before the core.
    include("${CMAKE_CURRENT_SOURCE_DIR}/../ios/cmake/IosFilesystemBackDeploy.cmake")

    # Drawing on the GPU: Artist's Skia backend on Metal, with the Skia that ios/build-skia.sh
    # builds (arm64, so device builds only; ios/build.sh passes it). Without it Artist draws with
    # Quartz on the CPU, which on an iPad mini 2 took over a second to redraw the window.
    set(NANOQ_IOS_SKIA "" CACHE PATH "Skia for iOS (vcpkg's installed tree), to draw with Skia on Metal")
    if(NANOQ_IOS_SKIA)
        set(ARTIST_SKIA ON CACHE BOOL "" FORCE)
        set(ARTIST_QUARTZ_2D OFF CACHE BOOL "" FORCE)
        set(ARTIST_SKIA_PREBUILT OFF CACHE BOOL "" FORCE)
        list(PREPEND CMAKE_PREFIX_PATH "${NANOQ_IOS_SKIA}")
        list(PREPEND CMAKE_FIND_ROOT_PATH "${NANOQ_IOS_SKIA}")
    else()
        set(ARTIST_SKIA OFF CACHE BOOL "" FORCE)
        set(ARTIST_QUARTZ_2D ON CACHE BOOL "" FORCE)
    endif()
endif()

if(NANOQ_ANDROID)
    # As Soundshed Guitar's Android build (android/CMakeLists.txt): Wasmtime has no Android C API
    # bundle, and the SIMD level matters only to an x86_64 emulator.
    set(GUITARFX_CORE_ENABLE_WASM_EFFECTS OFF CACHE BOOL "" FORCE)
    set(GUITARFX_CORE_SIMD_LEVEL "sse2" CACHE STRING "" FORCE)

    # Drawing on the GPU: Artist's Skia backend on OpenGL ES, with the Skia that
    # nanoq/android/build-skia.sh builds (arm64-v8a). Elements is configured with its headless
    # host, which needs no system libraries, and Nano Q compiles its own Android host in its
    # place (Q_PLUG_ELEMENTS_HOST_SOURCES, below).
    set(NANOQ_ANDROID_SKIA "" CACHE PATH "Skia for Android (vcpkg's installed tree, nanoq/android/build-skia.sh)")
    if(NOT NANOQ_ANDROID_SKIA OR NOT EXISTS "${NANOQ_ANDROID_SKIA}/share/unofficial-skia/unofficial-skia-config.cmake")
        message(FATAL_ERROR "Nano Q for Android draws with Skia: build it with nanoq/android/build-skia.ps1 "
                            "(or build-skia.sh), which installs it in nanoq/android/skia/arm64-android-nanoq. "
                            "NANOQ_ANDROID_SKIA='${NANOQ_ANDROID_SKIA}'")
    endif()
    if(NOT ANDROID_ABI STREQUAL "arm64-v8a")
        message(FATAL_ERROR "Nano Q for Android is built for arm64-v8a only (its Skia is); ANDROID_ABI=${ANDROID_ABI}")
    endif()
    set(ELEMENTS_HOST_UI_LIBRARY "headless" CACHE STRING "" FORCE)
    set(ELEMENTS_SKIA ON CACHE BOOL "" FORCE)
    set(ELEMENTS_CAIRO OFF CACHE BOOL "" FORCE)
    set(ARTIST_SKIA ON CACHE BOOL "" FORCE)
    set(ARTIST_SKIA_PREBUILT OFF CACHE BOOL "" FORCE)
    list(PREPEND CMAKE_PREFIX_PATH "${NANOQ_ANDROID_SKIA}")
    list(PREPEND CMAKE_FIND_ROOT_PATH "${NANOQ_ANDROID_SKIA}")
endif()

# clap-wrapper, declared first for the same reason, at the commit Q pins. Its Linux standalone
# takes patches/clap-wrapper-x11-standalone.patch: as published its loop never reads its timers, so
# it spins on a whole core, its window ignores resizes, and it opens ALSA with four periods. The
# patch also gives the standalone the whole screen when SOUNDSHED_KIOSK is set (tools/linux-kiosk).
# Every build takes patches/clap-wrapper-vst3-plugin-api.patch: the VST3 view's
# setContentScaleFactor lacked PLUGIN_API, which is __stdcall on 32-bit Windows (x86-sse3
# variant), so the override did not compile there. Elsewhere PLUGIN_API is empty.
# Every build takes patches/clap-wrapper-stream-xruns.patch: the standalone's audio callback
# ignored the underflow and overflow status RtAudio hands it, so the device settings could not
# say how many dropouts there have been. It counts them in StandaloneHost::streamXruns, from 0
# each time a stream opens (src/standalone/ClapWrapperDevices.cpp reads it).
FetchContent_Declare(clap_wrapper
    GIT_REPOSITORY https://github.com/cycfi/clap-wrapper.git
    GIT_TAG af23b0fa058b96430354d23b023db9d143467852 # Q v1.5.4's pin
    SOURCE_SUBDIR do-not-add
    PATCH_COMMAND ${CMAKE_COMMAND}
    -DPATCH=${CMAKE_CURRENT_SOURCE_DIR}/patches/clap-wrapper-x11-standalone.patch
    -P ${CMAKE_CURRENT_SOURCE_DIR}/ios/cmake/ApplyPatch.cmake
    COMMAND ${CMAKE_COMMAND}
    -DPATCH=${CMAKE_CURRENT_SOURCE_DIR}/patches/clap-wrapper-vst3-plugin-api.patch
    -P ${CMAKE_CURRENT_SOURCE_DIR}/ios/cmake/ApplyPatch.cmake
    COMMAND ${CMAKE_COMMAND}
    -DPATCH=${CMAKE_CURRENT_SOURCE_DIR}/patches/clap-wrapper-stream-xruns.patch
    -P ${CMAKE_CURRENT_SOURCE_DIR}/ios/cmake/ApplyPatch.cmake)

# ── The engine ──────────────────────────────────────────────────────────────────
# nlohmann_json first, so that core and Q share one copy.
set(GUITARFX_CORE_FETCH_DEPS ON CACHE BOOL "" FORCE)
# No WebView here, so no web UI bundle to build (and no Node needed).
set(GUITARFX_CORE_BUILD_WEB_UI OFF CACHE BOOL "" FORCE)
# Nano Q has no other network on Linux (core picks the transport; a no-op elsewhere).
set(GUITARFX_UICLIENT_CURL ON CACHE BOOL "" FORCE)
add_subdirectory("${CMAKE_CURRENT_SOURCE_DIR}/../core" "${CMAKE_BINARY_DIR}/core")

# Linux draws with Cairo, which Elements would choose anyway, but only on a first configure: after
# that the cached ARTIST_CAIRO stops it choosing, and it goes looking for OpenGL instead. With
# NANOQ_LINUX_SKIA it draws on the GPU, with a prebuilt Skia, through EGL.
if(CMAKE_SYSTEM_NAME STREQUAL "Linux")
    option(NANOQ_LINUX_SKIA "Draw with Skia on the GPU on Linux, not with Cairo on the CPU" OFF)
    if(NANOQ_LINUX_SKIA)
        set(ELEMENTS_SKIA ON CACHE BOOL "" FORCE)
        set(ELEMENTS_CAIRO OFF CACHE BOOL "" FORCE)
    else()
        set(ELEMENTS_CAIRO ON CACHE BOOL "" FORCE)
    endif()
endif()

FetchContent_MakeAvailable(q)
q_plug_settings()

# Direct2D's SDK helpers are marked __forceinline, but MSVC can intentionally leave
# them un-inlined (notably in debug builds). Artist owns the warning-producing TUs.
if(MSVC AND TARGET artist)
    target_compile_options(artist PRIVATE /wd4714)
endif()
if(MSVC AND TARGET elements)
    # Third-party noise from Quill (alignas padding C4324, unused params C4100) and
    # Cycfi Elements itself (shadowing C4458/C4459, deprecated enum bitwise op C5054) under /W4.
    target_compile_options(elements PRIVATE /wd4324 /wd4100 /wd4458 /wd4459 /wd5054)
endif()

# ── Nano Q ──────────────────────────────────────────────────────────────────────
set(NANOQ_ID "com.soundshed.guitar.nanoq")
set(NANOQ_NAME "Soundshed Nano Q")

file(GLOB_RECURSE NANOQ_SOURCES CONFIGURE_DEPENDS "${CMAKE_CURRENT_SOURCE_DIR}/src/*.cpp")
# The CLAP entry is compiled by clap-wrapper once per format, not into the impl library.
list(FILTER NANOQ_SOURCES EXCLUDE REGEX "clap_entry[.]cpp$")
# src/standalone/ talks to clap-wrapper's standalone host, which only the standalone executable
# has: it is compiled into that target alone (below), so the plugin formats never reference it.
list(FILTER NANOQ_SOURCES EXCLUDE REGEX "/src/standalone/[^/]*$")
# The UI as a child of another framework's window, for Soundshed Guitar's JUCE editor
# (juce/cmake/NanoQUi.cmake). QPlug gives Nano Q its view, so Nano Q does not need it.
list(FILTER NANOQ_SOURCES EXCLUDE REGEX "/src/ui/EmbeddedUi[.]cpp$")

# macOS: the open and save dialogs are AppKit panels (src/FileDialogs_mac.mm), built with ARC so
# the panel outlives the call that shows it. iOS: a document picker (src/FileDialogs_ios.mm), and
# QPlug's view glue for UIKit.
if(NANOQ_IOS)
    set(NANOQ_APPLE_SOURCES
        "${CMAKE_CURRENT_SOURCE_DIR}/src/FileDialogs_ios.mm"
        "${CMAKE_CURRENT_SOURCE_DIR}/ios/q_plug_host_view.mm")
    set_source_files_properties(${NANOQ_APPLE_SOURCES} PROPERTIES COMPILE_OPTIONS "-fobjc-arc")
    # UniformTypeIdentifiers is iOS 14: weak, so a legacy (iOS 12) build still loads.
    set(NANOQ_APPLE_FRAMEWORKS "-framework UIKit" "-weak_framework UniformTypeIdentifiers")
    if(NANOQ_IOS_SKIA)
        list(APPEND NANOQ_APPLE_FRAMEWORKS "-framework Metal" "-framework QuartzCore")
    endif()
    list(APPEND NANOQ_SOURCES ${NANOQ_APPLE_SOURCES})
elseif(APPLE)
    enable_language(OBJCXX)
    # And the Jam tab's web pages in a WKWebView (src/WebView_mac.mm).
    set(NANOQ_APPLE_SOURCES
        "${CMAKE_CURRENT_SOURCE_DIR}/src/FileDialogs_mac.mm"
        "${CMAKE_CURRENT_SOURCE_DIR}/src/WebView_mac.mm")
    set_source_files_properties(${NANOQ_APPLE_SOURCES} PROPERTIES COMPILE_OPTIONS "-fobjc-arc")
    set(NANOQ_APPLE_FRAMEWORKS "-framework AppKit" "-framework UniformTypeIdentifiers" "-framework WebKit")
    list(APPEND NANOQ_SOURCES ${NANOQ_APPLE_SOURCES})
endif()
# Android: QPlug's view glue for the activity's window (the Elements host is added below).
if(NANOQ_ANDROID)
    list(APPEND NANOQ_SOURCES "${CMAKE_CURRENT_SOURCE_DIR}/android/q_plug_host_view.cpp")
endif()

add_library(nanoq_impl STATIC ${NANOQ_SOURCES})
target_include_directories(nanoq_impl PRIVATE
    "${CMAKE_CURRENT_SOURCE_DIR}/src")
target_compile_definitions(nanoq_impl PRIVATE
    NANOQ_VERSION="${PROJECT_VERSION}"
    NANOQ_ID="${NANOQ_ID}"
    NANOQ_NAME="${NANOQ_NAME}")
# q_plug is PRIVATE on purpose (see Q's example CMakeLists): the format modules link it but must
# not inherit its compile options. clap is PUBLIC because the entry shim needs it.
target_link_libraries(nanoq_impl PRIVATE q_plug SoundshedGuitarCore SoundshedUiClient PUBLIC clap)
# MSVC reads a source with no BOM in the system code page, as clang and gcc do not: the on-screen
# keyboard's U"€£°§…" came out as other characters, and a U'€' does not compile at all.
if(MSVC)
    target_compile_options(nanoq_impl PRIVATE /utf-8)
endif()
if(APPLE)
    target_link_libraries(nanoq_impl PRIVATE ${NANOQ_APPLE_FRAMEWORKS})
endif()

# Windows: the Jam tab's YouTube player and scale explorer are web pages, shown in a WebView2
# child window (src/WebView_win.cpp). The SDK comes from NuGet at the version the JUCE build uses;
# the loader links statically, so no WebView2Loader.dll has to sit beside the plugin. Without it
# the Jam tab opens those pages in the browser instead.
if(WIN32)
    set(NANOQ_WEBVIEW2_VERSION "1.0.3856.49" CACHE STRING "WebView2 NuGet package version")
    set(_nanoq_wv2 "${CMAKE_BINARY_DIR}/_deps/microsoft.web.webview2/${NANOQ_WEBVIEW2_VERSION}")
    if(NOT EXISTS "${_nanoq_wv2}/build/native/include/WebView2.h")
        set(_nanoq_wv2_pkg "${CMAKE_BINARY_DIR}/_deps/microsoft.web.webview2.${NANOQ_WEBVIEW2_VERSION}.nupkg")
        file(DOWNLOAD "https://www.nuget.org/api/v2/package/Microsoft.Web.WebView2/${NANOQ_WEBVIEW2_VERSION}" "${_nanoq_wv2_pkg}"
             STATUS _nanoq_wv2_status TLS_VERIFY ON)
        list(GET _nanoq_wv2_status 0 _nanoq_wv2_code)
        if(_nanoq_wv2_code EQUAL 0)
            file(ARCHIVE_EXTRACT INPUT "${_nanoq_wv2_pkg}" DESTINATION "${_nanoq_wv2}")
        endif()
    endif()
    # The compiler's target, not CMAKE_SYSTEM_PROCESSOR: under Ninja that is the host's (AMD64)
    # even in a 32-bit MSVC environment.
    guitarfx_detect_windows_arch(_nanoq_target_arch)
    if(_nanoq_target_arch MATCHES "^(arm64|arm64ec|aarch64)$")
        set(_nanoq_wv2_arch arm64)
    elseif(_nanoq_target_arch MATCHES "^(x86|win32|i386|i686)$")
        set(_nanoq_wv2_arch x86)
    else()
        set(_nanoq_wv2_arch x64)
    endif()
    set(_nanoq_wv2_lib "${_nanoq_wv2}/build/native/${_nanoq_wv2_arch}/WebView2LoaderStatic.lib")
    if(EXISTS "${_nanoq_wv2}/build/native/include/WebView2.h" AND EXISTS "${_nanoq_wv2_lib}")
        target_include_directories(nanoq_impl PRIVATE "${_nanoq_wv2}/build/native/include")
        target_link_libraries(nanoq_impl PRIVATE "${_nanoq_wv2_lib}" version)
        target_compile_definitions(nanoq_impl PRIVATE NANOQ_WEBVIEW2=1)
    else()
        message(WARNING "WebView2 SDK not found: the Jam tab opens its web pages in the browser")
    endif()
endif()
# macOS has a web view of its own (src/WebView_mac.mm), so src/WebView.cpp leaves out its stand-in
# that has none.
if(APPLE AND NOT NANOQ_IOS)
    target_compile_definitions(nanoq_impl PRIVATE NANOQ_WEBVIEW_NATIVE=1)
endif()
# iOS: Elements has no UIKit host of its own. QPlug compiles the host layer from this property, so
# pointing it at Nano Q's (nanoq/ios/elements_host) is all it takes.
if(NANOQ_IOS)
    set_property(GLOBAL PROPERTY Q_PLUG_ELEMENTS_HOST_SOURCES
        "${CMAKE_CURRENT_SOURCE_DIR}/ios/elements_host/base_view.mm"
        "${CMAKE_CURRENT_SOURCE_DIR}/ios/elements_host/key.mm"
        "${CMAKE_CURRENT_SOURCE_DIR}/ios/elements_host/shader_warmup.mm")
endif()
# Android: Elements has no host for it at all; Nano Q's (nanoq/android/elements_host) draws on
# OpenGL ES through EGL into the activity's Surface.
if(NANOQ_ANDROID)
    set_property(GLOBAL PROPERTY Q_PLUG_ELEMENTS_HOST_SOURCES
        "${CMAKE_CURRENT_SOURCE_DIR}/android/elements_host/base_view.cpp"
        "${CMAKE_CURRENT_SOURCE_DIR}/android/elements_host/key.cpp")
    target_link_libraries(nanoq_impl PUBLIC EGL GLESv3 android log)
endif()
q_plug_add_host(nanoq_impl SoundshedNanoQ)

# A precompiled header for the UI. Parsing Elements and ui/shell/Shell.h was ~9 s of the ~10 s each UI
# file took to compile on its own; with them precompiled a file takes ~1.5 s. Only the sources that
# include ui/shell/Shell.h use it (read at configure time), so the engine, the platform glue and the
# Elements host layer QPlug adds above never see its names. A source that starts including
# Shell.h compiles without the PCH until the next configure.
target_precompile_headers(nanoq_impl PRIVATE <elements.hpp> "${CMAKE_CURRENT_SOURCE_DIR}/src/ui/shell/Shell.h")
get_target_property(_nanoq_impl_sources nanoq_impl SOURCES)
foreach(_src IN LISTS _nanoq_impl_sources)
    set(_uses_shell)
    if(EXISTS "${_src}")
        file(STRINGS "${_src}" _uses_shell REGEX "^#include \"ui/shell/Shell.h\"")
    endif()
    if(NOT _uses_shell)
        set_source_files_properties("${_src}" PROPERTIES SKIP_PRECOMPILE_HEADERS ON)
    endif()
endforeach()

# Fonts Nano Q draws with. Elements finds fonts only beside the plugin. The static cuts in
# core/nativeui/fonts (made by tools/gen-nano-fonts.mjs): Inter for every theme, and the theme fonts
# for the themes that set them. Open Sans stays for anything Elements draws itself.
get_property(_nanoq_elements GLOBAL PROPERTY Q_PLUG_ELEMENTS_SOURCE_DIR)
set(_nanoq_fonts "${CMAKE_CURRENT_SOURCE_DIR}/../core/nativeui/fonts")
file(GLOB _nanoq_font_cuts CONFIGURE_DEPENDS "${_nanoq_fonts}/*.ttf")
set(ELEMENTS_FONTS ${_nanoq_font_cuts} "${_nanoq_elements}/resources/fonts/OpenSans-Regular.ttf")

# The engine's runtime data: factory presets, layouts, metronome clicks and demo audio from ui/ in
# its resource root (the web UI itself is not shipped).
set(_NANOQ_UI_DATA_DIRS presets assets metronome demo data images)

if(NANOQ_IOS)
    include("${CMAKE_CURRENT_SOURCE_DIR}/ios/cmake/NanoQIos.cmake")
    return()
endif()
if(NANOQ_ANDROID)
    include("${CMAKE_CURRENT_SOURCE_DIR}/android/cmake/NanoQAndroid.cmake")
    return()
endif()

make_clapfirst_plugins(
    TARGET_NAME nanoq
    IMPL_TARGET nanoq_impl
    OUTPUT_NAME "${NANOQ_NAME}"
    # QPlug's shim, plus the host pointer the controller needs to ask for a values rescan.
    ENTRY_SOURCE "${CMAKE_CURRENT_SOURCE_DIR}/src/clap_entry.cpp"
    BUNDLE_IDENTIFIER "${NANOQ_ID}"
    BUNDLE_VERSION "${PROJECT_VERSION}"
    COPY_AFTER_BUILD FALSE
    WINDOWS_FOLDER_VST3 TRUE
    PLUGIN_FORMATS ${Q_PLUG_PLUGIN_FORMATS}
    STANDALONE_CONFIGURATIONS
        standalone "${NANOQ_NAME}" "${NANOQ_ID}"
    # The standalone app's icon (made by tools/gen-nanoq-icons.mjs; iOS takes its asset catalog).
    STANDALONE_MACOS_ICON "${CMAKE_CURRENT_SOURCE_DIR}/resources/icon/NanoQ.icns"
    STANDALONE_WINDOWS_ICON "${CMAKE_CURRENT_SOURCE_DIR}/resources/icon/NanoQ.ico"
    ASSET_OUTPUT_DIRECTORY "${CMAKE_BINARY_DIR}/products"
    AUV2_MANUFACTURER_NAME "Soundshed"
    AUV2_MANUFACTURER_CODE "Shed"
    AUV2_SUBTYPE_CODE "SGNQ"
    AUV2_INSTRUMENT_TYPE "aufx")

q_plug_separate_import_libs(nanoq)

# clap-wrapper copies the macOS icon into the standalone's bundle as Resources/Icon.icns, but its
# Info.plist template leaves CFBundleIconFile empty, so the app would still show the generic icon.
# Name the file in a copy of that template. Done at configure time, where CMake writes a bundle's
# Info.plist: a POST_BUILD edit would be undone by the next configure without a relink.
if(APPLE AND TARGET nanoq_standalone)
    get_target_property(_nanoq_sa_plist_in nanoq_standalone MACOSX_BUNDLE_INFO_PLIST)
    file(READ "${_nanoq_sa_plist_in}" _nanoq_sa_plist)
    string(REGEX REPLACE "(<key>CFBundleIconFile</key>[ \t\r\n]*<string>)(</string>)" "\\1Icon\\2"
        _nanoq_sa_plist "${_nanoq_sa_plist}")
    set(_nanoq_sa_plist_out "${CMAKE_CURRENT_BINARY_DIR}/nanoq_standalone_Info.plist.in")
    # Its ${MACOSX_BUNDLE_...} placeholders stay for CMake to fill in, so a plain write, made
    # only when the text changes.
    set(_nanoq_sa_plist_old "")
    if(EXISTS "${_nanoq_sa_plist_out}")
        file(READ "${_nanoq_sa_plist_out}" _nanoq_sa_plist_old)
    endif()
    if(NOT _nanoq_sa_plist_old STREQUAL _nanoq_sa_plist)
        file(WRITE "${_nanoq_sa_plist_out}" "${_nanoq_sa_plist}")
    endif()
    set_target_properties(nanoq_standalone PROPERTIES MACOSX_BUNDLE_INFO_PLIST "${_nanoq_sa_plist_out}")
endif()

# The standalone app's audio and MIDI device controls (src/StandaloneDevices.h): the backend over
# clap-wrapper's standalone host is built into the standalone executable only, where that host
# (getStandaloneHost, RtAudio, RtMidi) exists, and registers itself at static initialisation. A
# plugin format links no backend, so it offers no device settings and needs none of those symbols.
if(TARGET nanoq_standalone)
    target_sources(nanoq_standalone PRIVATE "${CMAKE_CURRENT_SOURCE_DIR}/src/standalone/ClapWrapperDevices.cpp")
    target_include_directories(nanoq_standalone PRIVATE
        "${CMAKE_CURRENT_SOURCE_DIR}/src"
        "${CMAKE_CURRENT_SOURCE_DIR}/../core/src") # i18n/Strings.h; nanoq_impl brings the library
endif()
q_plug_fix_auv2_plist(nanoq)

# ── Fonts and runtime data ──────────────────────────────────────────────────────
q_plug_add_resources(nanoq)

# The engine's data lands where the fonts do: "<name> Resources" beside a CLAP or the standalone
# app, and Contents/Resources inside a VST3 or AU bundle. Nano Q's own code finds either
# (Paths.cpp).
foreach(_format clap vst3 auv2 standalone)
    set(_target nanoq_${_format})
    if(NOT TARGET ${_target})
        continue()
    endif()
    if(NOT APPLE AND _format MATCHES "^(clap|standalone)$")
        set(_dest "$<TARGET_FILE_DIR:${_target}>/$<TARGET_PROPERTY:${_target},OUTPUT_NAME> Resources")
    else()
        set(_dest "$<TARGET_FILE_DIR:${_target}>/../Resources")
    endif()
    set(_commands)
    foreach(_dir IN LISTS _NANOQ_UI_DATA_DIRS)
        list(APPEND _commands COMMAND ${CMAKE_COMMAND} -E copy_directory
            "${CMAKE_CURRENT_SOURCE_DIR}/../core/ui/${_dir}" "${_dest}/ui/${_dir}")
    endforeach()
    if((WIN32 OR (APPLE AND NOT NANOQ_IOS)) AND EXISTS "${CMAKE_CURRENT_SOURCE_DIR}/../core/ui/dist/vendor/alphatab")
        list(APPEND _commands COMMAND ${CMAKE_COMMAND} -E copy_directory
            "${CMAKE_CURRENT_SOURCE_DIR}/../core/ui/dist/vendor/alphatab" "${_dest}/ui/alphatab")
    endif()
    # Elements' X11 host looks for a program's fonts in "resources" beside it, and finds
    # "<name> Resources" only in a plugin. Without this, a standalone started by its full path
    # draws in whatever the system falls back to.
    if(_format STREQUAL "standalone" AND CMAKE_SYSTEM_NAME STREQUAL "Linux")
        list(APPEND _commands COMMAND ${CMAKE_COMMAND} -E create_symlink
            "${NANOQ_NAME} Resources" "$<TARGET_FILE_DIR:${_target}>/resources")
    endif()
    add_custom_command(TARGET ${_target} POST_BUILD ${_commands}
        COMMENT "Copying engine data into ${_target}" VERBATIM)
endforeach()

# ── Tests ───────────────────────────────────────────────────────────────────────
# What can run with no host and no view: the engine and the threads it does not own. Built from
# the sources they need rather than nanoq_impl, which would bring QPlug and Elements along.
enable_testing()

add_executable(NanoQEngineDialogTests
    "${CMAKE_CURRENT_SOURCE_DIR}/tests/EngineDialogLifetimeTests.cpp"
    "${CMAKE_CURRENT_SOURCE_DIR}/src/Engine.cpp"
    "${CMAKE_CURRENT_SOURCE_DIR}/src/FileBrowsing.cpp"
    "${CMAKE_CURRENT_SOURCE_DIR}/src/FileDialogs.cpp"
    "${CMAKE_CURRENT_SOURCE_DIR}/src/Log.cpp"
    "${CMAKE_CURRENT_SOURCE_DIR}/src/Paths.cpp"
    "${CMAKE_CURRENT_SOURCE_DIR}/src/StandaloneDevices.cpp")
target_include_directories(NanoQEngineDialogTests PRIVATE "${CMAKE_CURRENT_SOURCE_DIR}/src")
target_compile_definitions(NanoQEngineDialogTests PRIVATE
    NANOQ_VERSION="${PROJECT_VERSION}"
    NANOQ_ID="${NANOQ_ID}"
    NANOQ_NAME="${NANOQ_NAME}")
target_link_libraries(NanoQEngineDialogTests PRIVATE SoundshedGuitarCore SoundshedUiClient)
if(APPLE)
    target_sources(NanoQEngineDialogTests PRIVATE ${NANOQ_APPLE_SOURCES})
    target_link_libraries(NanoQEngineDialogTests PRIVATE ${NANOQ_APPLE_FRAMEWORKS})
endif()
if(WIN32)
    target_link_libraries(NanoQEngineDialogTests PRIVATE ole32 uuid)
endif()
add_test(NAME NanoQEngineDialogTests COMMAND NanoQEngineDialogTests)

add_executable(NanoQDragGestureTests "${CMAKE_CURRENT_SOURCE_DIR}/tests/DragGestureTests.cpp")
target_include_directories(NanoQDragGestureTests PRIVATE "${CMAKE_CURRENT_SOURCE_DIR}/src")
add_test(NAME NanoQDragGestureTests COMMAND NanoQDragGestureTests)

add_executable(NanoQStageZoomTests "${CMAKE_CURRENT_SOURCE_DIR}/tests/StageZoomTests.cpp")
target_include_directories(NanoQStageZoomTests PRIVATE "${CMAKE_CURRENT_SOURCE_DIR}/src")
add_test(NAME NanoQStageZoomTests COMMAND NanoQStageZoomTests)

# The standalone's device latency guard and its MIDI output queue.
add_executable(NanoQStandaloneDeviceTests "${CMAKE_CURRENT_SOURCE_DIR}/tests/StandaloneDeviceTests.cpp")
target_include_directories(NanoQStandaloneDeviceTests PRIVATE "${CMAKE_CURRENT_SOURCE_DIR}/src")
add_test(NAME NanoQStandaloneDeviceTests COMMAND NanoQStandaloneDeviceTests)

# The Android apps' MIDI: a port's bytes as messages, and the device controls with no audio half.
add_executable(NanoQMidiDeviceTests
    "${CMAKE_CURRENT_SOURCE_DIR}/tests/MidiDeviceTests.cpp"
    "${CMAKE_CURRENT_SOURCE_DIR}/src/StandaloneDevices.cpp")
target_include_directories(NanoQMidiDeviceTests PRIVATE "${CMAKE_CURRENT_SOURCE_DIR}/src")
target_link_libraries(NanoQMidiDeviceTests PRIVATE SoundshedGuitarCore)
add_test(NAME NanoQMidiDeviceTests COMMAND NanoQMidiDeviceTests)

# What the in-app file picker knows, and Linux's HTTP transport against a server on loopback.
add_executable(NanoQFileBrowsingTests
    "${CMAKE_CURRENT_SOURCE_DIR}/tests/FileBrowsingTests.cpp"
    "${CMAKE_CURRENT_SOURCE_DIR}/src/FileBrowsing.cpp")
target_include_directories(NanoQFileBrowsingTests PRIVATE "${CMAKE_CURRENT_SOURCE_DIR}/src")
target_link_libraries(NanoQFileBrowsingTests PRIVATE SoundshedGuitarCore)
add_test(NAME NanoQFileBrowsingTests COMMAND NanoQFileBrowsingTests)

if(CMAKE_SYSTEM_NAME STREQUAL "Linux")
    add_executable(NanoQHttpCurlTests "${CMAKE_CURRENT_SOURCE_DIR}/tests/HttpCurlTests.cpp")
    target_link_libraries(NanoQHttpCurlTests PRIVATE SoundshedUiClient)
    add_test(NAME NanoQHttpCurlTests COMMAND NanoQHttpCurlTests)
endif()

add_executable(NanoQKeyboardLayoutTests "${CMAKE_CURRENT_SOURCE_DIR}/tests/KeyboardLayoutTests.cpp")
target_include_directories(NanoQKeyboardLayoutTests PRIVATE "${CMAKE_CURRENT_SOURCE_DIR}/src")
if(MSVC)
    target_compile_options(NanoQKeyboardLayoutTests PRIVATE /utf-8) # as nanoq_impl
endif()
add_test(NAME NanoQKeyboardLayoutTests COMMAND NanoQKeyboardLayoutTests)

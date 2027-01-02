# nano-rune/ios — the engine side of the Rust Rune UI for iOS and iPadOS: the core and
# soundshed_rune_bridge, built for the Simulator or a device. nano-rune/ios/build.sh configures
# this with CMAKE_SYSTEM_NAME=iOS and puts the bridge in the app's Frameworks folder, where the
# Rust UI loads it as it loads the bridge DLL on the desktop (src/bridge.rs, find_bridge_dll).
#
# The bridge is a shared library so CMake resolves the core's whole link (NAM, Demucs, SQLite and
# the rest) once, and the Rust side keeps one loader for every platform.

cmake_minimum_required(VERSION 3.25)
project(SoundshedRuneIos LANGUAGES C CXX OBJC OBJCXX)

if(NOT CMAKE_SYSTEM_NAME STREQUAL "iOS")
    message(FATAL_ERROR "nano-rune/ios is for iOS only: configure it with -DCMAKE_SYSTEM_NAME=iOS (nano-rune/ios/build.sh does)")
endif()

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)
set(CMAKE_POSITION_INDEPENDENT_CODE ON)

get_filename_component(REPO_ROOT "${CMAKE_CURRENT_SOURCE_DIR}/../.." ABSOLUTE)

# As Nano Q's iOS build (nanoq/CMakeLists.txt): Wasmtime has no iOS C API bundle and iOS allows no
# JIT, and the SIMD level matters only to the x86_64 Simulator.
set(GUITARFX_CORE_ENABLE_WASM_EFFECTS OFF CACHE BOOL "" FORCE)
set(GUITARFX_CORE_SIMD_LEVEL "sse2" CACHE STRING "" FORCE)
set(GUITARFX_CORE_FETCH_DEPS ON CACHE BOOL "" FORCE)
# The Rust UI draws itself; the web UI's files are copied into the app by build.sh, not built here.
set(GUITARFX_CORE_BUILD_WEB_UI OFF CACHE BOOL "" FORCE)
# Below iOS 13: std::filesystem built into the app (a no-op at the default 15.0). Before the core.
include("${REPO_ROOT}/ios/cmake/IosFilesystemBackDeploy.cmake")

add_subdirectory("${REPO_ROOT}/core" "${CMAKE_BINARY_DIR}/core")

add_library(soundshed_rune_bridge SHARED
    "${REPO_ROOT}/nano-rune/bridge/AppHost.h"
    "${REPO_ROOT}/nano-rune/bridge/RuneBridge.cpp"
    "${REPO_ROOT}/nano-rune/bridge/RuneBridge.h"
    "${REPO_ROOT}/nano-rune/bridge/RuneBridgePlatform.cpp"
    "${REPO_ROOT}/nano-rune/bridge/RuneBridgePlatform.h"
    "${CMAKE_CURRENT_SOURCE_DIR}/native/IosHost.h"
    "${CMAKE_CURRENT_SOURCE_DIR}/native/IosHost.mm"
    # Shared with Nano Q's iOS app: the audio session and the RemoteIO unit.
    "${REPO_ROOT}/nanoq/ios/app/AudioIO.mm"
)
set_source_files_properties(
    "${CMAKE_CURRENT_SOURCE_DIR}/native/IosHost.mm" "${REPO_ROOT}/nanoq/ios/app/AudioIO.mm"
    PROPERTIES COMPILE_OPTIONS "-fobjc-arc")
target_include_directories(soundshed_rune_bridge PRIVATE
    "${CMAKE_CURRENT_SOURCE_DIR}/native"
    "${REPO_ROOT}/nano-rune/bridge"
    "${REPO_ROOT}/nanoq/ios/app"
    "${REPO_ROOT}/nanoq/src")
# As Nano Q's: an A7 glitched at less than 256 frames.
if(CMAKE_OSX_DEPLOYMENT_TARGET VERSION_LESS 13.0)
    target_compile_definitions(soundshed_rune_bridge PRIVATE NANOQ_IOS_BUFFER_FRAMES=256)
endif()
target_link_libraries(soundshed_rune_bridge PRIVATE SoundshedGuitarCore
    "-framework AVFoundation" "-framework AudioToolbox" "-framework Foundation" "-framework UIKit")
set_target_properties(soundshed_rune_bridge PROPERTIES
    # Loaded from <App>.app/Frameworks by path; @rpath keeps the install name position-free.
    INSTALL_NAME_DIR "@rpath"
    BUILD_WITH_INSTALL_NAME_DIR ON
    # Only the ssg_bridge_* C ABI is meant to be visible.
    CXX_VISIBILITY_PRESET hidden
    VISIBILITY_INLINES_HIDDEN ON
)

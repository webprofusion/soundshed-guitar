# nano-rune/android: the engine side of the Rust Rune UI for Android. The core and
# libsoundshed_rune_bridge.so, with the app's audio (Oboe), network and Java glue in it. Gradle
# (app/build.gradle.kts) configures this with the NDK's toolchain; the Rust UI, which Gradle builds
# with cargo, loads the bridge by name (nano-rune/src/bridge.rs). See docs/plans/rune-android.md.

cmake_minimum_required(VERSION 3.25)
project(SoundshedRuneAndroid LANGUAGES C CXX)

if(NOT ANDROID)
    message(FATAL_ERROR "nano-rune/android is for Android only: build it with Gradle (nano-rune/android/deploy.bat)")
endif()

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)
set(CMAKE_POSITION_INDEPENDENT_CODE ON)

get_filename_component(REPO_ROOT "${CMAKE_CURRENT_SOURCE_DIR}/../.." ABSOLUTE)

# As the other Android builds (android/CMakeLists.txt, nanoq/CMakeLists.txt): Wasmtime has no
# Android C API, the SIMD level matters only to x86_64, and WDL needs a signed char.
set(GUITARFX_CORE_ENABLE_WASM_EFFECTS OFF CACHE BOOL "" FORCE)
set(GUITARFX_CORE_SIMD_LEVEL "sse2" CACHE STRING "" FORCE)
set(GUITARFX_CORE_FETCH_DEPS ON CACHE BOOL "" FORCE)
set(GUITARFX_CORE_BUILD_WEB_UI OFF CACHE BOOL "" FORCE)
add_compile_options(-fsigned-char)

add_subdirectory("${REPO_ROOT}/core" "${CMAKE_BINARY_DIR}/core")

# Oboe comes from Gradle, as a prefab package (com.google.oboe:oboe in app/build.gradle.kts).
find_package(oboe REQUIRED CONFIG)

add_library(soundshed_rune_bridge SHARED
    "${REPO_ROOT}/nano-rune/bridge/RuneBridge.cpp"
    "${REPO_ROOT}/nano-rune/bridge/RuneBridgePlatform.cpp"
    "${CMAKE_CURRENT_SOURCE_DIR}/native/AndroidHost.cpp"
    "${CMAKE_CURRENT_SOURCE_DIR}/native/AndroidHttp.cpp"
    # Shared with Nano Q's Android app: the full-duplex Oboe streams.
    "${REPO_ROOT}/nanoq/android/native/AudioIO.cpp"
    # Shared with it too: the MIDI devices, and Settings > MIDI Devices' requests.
    "${REPO_ROOT}/nanoq/android/native/MidiDevices.cpp"
    "${REPO_ROOT}/nanoq/src/StandaloneDevices.cpp"
    # Shared with both other Android apps: the callback's cores, and USB interfaces whose only
    # format AAudio's MMAP path mangles.
    "${REPO_ROOT}/juce/source/AndroidAudioThread.cpp"
    "${REPO_ROOT}/juce/source/AndroidUsbAudioPath.cpp")
target_include_directories(soundshed_rune_bridge PRIVATE
    "${CMAKE_CURRENT_SOURCE_DIR}/native"
    "${REPO_ROOT}/nano-rune/bridge"
    "${REPO_ROOT}/nanoq/android/native"
    "${REPO_ROOT}/nanoq/src"
    "${REPO_ROOT}/juce/source")
target_link_libraries(soundshed_rune_bridge PRIVATE SoundshedGuitarCore oboe::oboe android log)
# A 16 KB page size, which Android 15 devices may use and Play requires of new apps.
target_link_options(soundshed_rune_bridge PRIVATE "-Wl,-z,max-page-size=16384")
# Only the ssg_bridge_* C ABI and the JNI entry points are meant to be visible.
set_target_properties(soundshed_rune_bridge PROPERTIES
    CXX_VISIBILITY_PRESET hidden
    VISIBILITY_INLINES_HIDDEN ON)

# Where Gradle packages the library from (AGP passes it as CMAKE_LIBRARY_OUTPUT_DIRECTORY).
if(CMAKE_LIBRARY_OUTPUT_DIRECTORY)
    set_target_properties(soundshed_rune_bridge PROPERTIES
        LIBRARY_OUTPUT_DIRECTORY "${CMAKE_LIBRARY_OUTPUT_DIRECTORY}")
endif()

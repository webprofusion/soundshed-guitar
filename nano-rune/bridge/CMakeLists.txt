cmake_minimum_required(VERSION 3.22)
project(SoundshedRuneBridge LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)
set(CMAKE_POLICY_DEFAULT_CMP0091 NEW)
set(CMAKE_MSVC_RUNTIME_LIBRARY "MultiThreaded$<$<CONFIG:Debug>:Debug>")

get_filename_component(REPO_ROOT "${CMAKE_CURRENT_SOURCE_DIR}/../.." ABSOLUTE)
set(CORE_BUILD_DIR "${REPO_ROOT}/core/build" CACHE PATH "Prebuilt core/build directory")

add_library(soundshed_rune_bridge SHARED
    RuneBridge.cpp
    RuneBridge.h
)

find_path(NLOHMANN_JSON_INCLUDE_DIR
    NAMES nlohmann/json.hpp
    HINTS
        "${CORE_BUILD_DIR}/_deps/nlohmann_json-src/include"
        "${REPO_ROOT}/juce/Builds/_deps/nlohmann_json-src/include"
        "${REPO_ROOT}/nanoq/build/_deps/nlohmann_json-src/include"
    REQUIRED
)

find_path(NAM_INCLUDE_DIR
    NAMES NAM/dsp.h
    HINTS
        "${CORE_BUILD_DIR}/_deps/neuralampmodelercore-src"
        "${REPO_ROOT}/juce/Builds/_deps/neuralampmodelercore-src"
        "${REPO_ROOT}/nanoq/build/_deps/neuralampmodelercore-src"
    REQUIRED
)

find_path(NAM_OVERSAMPLER_INCLUDE_DIR
    NAMES dsp/ResamplingContainer/ResamplingContainer.h
    HINTS
        "${CORE_BUILD_DIR}/_deps/nam_oversampler_audio_dsp_tools-src"
        "${REPO_ROOT}/juce/Builds/_deps/nam_oversampler_audio_dsp_tools-src"
        "${REPO_ROOT}/nanoq/build/_deps/nam_oversampler_audio_dsp_tools-src"
    REQUIRED
)

target_compile_definitions(soundshed_rune_bridge PRIVATE
    NOMINMAX
    WIN32_LEAN_AND_MEAN
)

target_include_directories(soundshed_rune_bridge PRIVATE
    "${REPO_ROOT}/core/src"
    "${REPO_ROOT}/core/src/compat"
    "${REPO_ROOT}/Dependencies/eigen"
    "${NLOHMANN_JSON_INCLUDE_DIR}"
    "${NAM_INCLUDE_DIR}"
    "${NAM_OVERSAMPLER_INCLUDE_DIR}"
)

# Link directly against the already-built core Release libraries so this builds in seconds.
set(CORE_CFG "$<IF:$<CONFIG:Debug>,Debug,Release>")

find_file(WASMTIME_LIB
    NAMES wasmtime.lib libwasmtime.a
    HINTS
        "${REPO_ROOT}/juce/Builds/_deps/guitarfx_wasmtime_src-src/lib"
        "${CORE_BUILD_DIR}/_deps/guitarfx_wasmtime_src-src/lib"
        "${REPO_ROOT}/nanoq/build/_deps/guitarfx_wasmtime_src-src/lib"
)

target_link_libraries(soundshed_rune_bridge PRIVATE
    "${CORE_BUILD_DIR}/${CORE_CFG}/SoundshedGuitarCore.lib"
    "${CORE_BUILD_DIR}/NeuralAmpModelerCore/${CORE_CFG}/NeuralAmpModelerCore.lib"
    "${CORE_BUILD_DIR}/FusedWaveNet/${CORE_CFG}/SoundshedGuitarFusedWaveNet.lib"
    "${CORE_BUILD_DIR}/PolyNotes/${CORE_CFG}/SoundshedGuitarPolyNotes.lib"
    "${CORE_BUILD_DIR}/Demucs/${CORE_CFG}/SoundshedGuitarDemucs.lib"
    "${CORE_BUILD_DIR}/${CORE_CFG}/guitarfx_miniz.lib"
    "${CORE_BUILD_DIR}/${CORE_CFG}/guitarfx_sqlite.lib"
)

if(WASMTIME_LIB)
    target_link_libraries(soundshed_rune_bridge PRIVATE "${WASMTIME_LIB}")
endif()

if(WIN32)
    target_link_libraries(soundshed_rune_bridge PRIVATE
        ws2_32 advapi32 userenv ntdll shell32 ole32 oleaut32 shlwapi avrt winhttp bcrypt winmm
    )

    # Optional WebView2 static SDK for the in-app Jam YouTube player (reusing JUCE/Nano Q's downloaded NuGet package).
    set(_wv2_arch "x64")
    if(CMAKE_GENERATOR_PLATFORM MATCHES "ARM64" OR CMAKE_SYSTEM_PROCESSOR MATCHES "ARM64|aarch64")
        set(_wv2_arch "arm64")
    endif()
    find_path(RUNE_WEBVIEW2_INCLUDE_DIR
        NAMES WebView2.h
        HINTS
            "${REPO_ROOT}/juce/Builds/_deps/microsoft.web.webview2/1.0.3856.49/build/native/include"
            "${REPO_ROOT}/nanoq/build/_deps/microsoft.web.webview2/1.0.3856.49/build/native/include"
            "${CORE_BUILD_DIR}/_deps/microsoft.web.webview2/1.0.3856.49/build/native/include"
    )
    find_file(RUNE_WEBVIEW2_LIB
        NAMES WebView2LoaderStatic.lib
        HINTS
            "${REPO_ROOT}/juce/Builds/_deps/microsoft.web.webview2/1.0.3856.49/build/native/${_wv2_arch}"
            "${REPO_ROOT}/nanoq/build/_deps/microsoft.web.webview2/1.0.3856.49/build/native/${_wv2_arch}"
            "${CORE_BUILD_DIR}/_deps/microsoft.web.webview2/1.0.3856.49/build/native/${_wv2_arch}"
    )
    if(RUNE_WEBVIEW2_INCLUDE_DIR AND RUNE_WEBVIEW2_LIB)
        target_include_directories(soundshed_rune_bridge PRIVATE "${RUNE_WEBVIEW2_INCLUDE_DIR}")
        target_link_libraries(soundshed_rune_bridge PRIVATE "${RUNE_WEBVIEW2_LIB}")
        target_compile_definitions(soundshed_rune_bridge PRIVATE SOUNDSHED_RUNE_WEBVIEW2=1)
        message(STATUS "SoundshedRuneBridge: WebView2 enabled for in-app YouTube player")
    endif()
endif()

cmake_minimum_required(VERSION 3.22)
project(SoundshedRuneBridge LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)
set(CMAKE_CXX_VISIBILITY_PRESET hidden)
set(CMAKE_VISIBILITY_INLINES_HIDDEN ON)
set(CMAKE_POLICY_DEFAULT_CMP0091 NEW)
set(CMAKE_MSVC_RUNTIME_LIBRARY "MultiThreaded$<$<CONFIG:Debug>:Debug>")

get_filename_component(REPO_ROOT "${CMAKE_CURRENT_SOURCE_DIR}/../.." ABSOLUTE)
set(CORE_BUILD_DIR "${REPO_ROOT}/core/build" CACHE PATH "Prebuilt core/build directory")

add_library(soundshed_rune_bridge SHARED
    AppHost.h
    RuneBridge.cpp
    RuneBridge.h
    RuneBridgePlatform.cpp
    RuneBridgePlatform.h
    Win32WebView2Base.h
    Win32YouTubeWebView.h
    Win32PracticeTabWebView.h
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
set(_lp "${CMAKE_STATIC_LIBRARY_PREFIX}")
set(_ls "${CMAKE_STATIC_LIBRARY_SUFFIX}")

find_file(WASMTIME_LIB
    NAMES wasmtime.lib libwasmtime.a
    HINTS
        "${REPO_ROOT}/juce/Builds/_deps/guitarfx_wasmtime_src-src/lib"
        "${CORE_BUILD_DIR}/_deps/guitarfx_wasmtime_src-src/lib"
        "${REPO_ROOT}/nanoq/build/_deps/guitarfx_wasmtime_src-src/lib"
)

target_link_libraries(soundshed_rune_bridge PRIVATE
    "${CORE_BUILD_DIR}/${CORE_CFG}/${_lp}SoundshedGuitarCore${_ls}"
    "${CORE_BUILD_DIR}/NeuralAmpModelerCore/${CORE_CFG}/${_lp}NeuralAmpModelerCore${_ls}"
    "${CORE_BUILD_DIR}/FusedWaveNet/${CORE_CFG}/${_lp}SoundshedGuitarFusedWaveNet${_ls}"
    "${CORE_BUILD_DIR}/PolyNotes/${CORE_CFG}/${_lp}SoundshedGuitarPolyNotes${_ls}"
    "${CORE_BUILD_DIR}/Demucs/${CORE_CFG}/${_lp}SoundshedGuitarDemucs${_ls}"
    "${CORE_BUILD_DIR}/${CORE_CFG}/${_lp}guitarfx_miniz${_ls}"
    "${CORE_BUILD_DIR}/${CORE_CFG}/${_lp}guitarfx_sqlite${_ls}"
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
    file(GLOB _wv2_roots LIST_DIRECTORIES true
        "${REPO_ROOT}/juce/Builds/_deps/microsoft.web.webview2/*"
        "${REPO_ROOT}/nanoq/build/_deps/microsoft.web.webview2/*"
        "${CORE_BUILD_DIR}/_deps/microsoft.web.webview2/*"
    )
    set(_wv2_inc_hints "")
    set(_wv2_lib_hints "")
    foreach(_root IN LISTS _wv2_roots)
        list(APPEND _wv2_inc_hints "${_root}/build/native/include")
        list(APPEND _wv2_lib_hints "${_root}/build/native/${_wv2_arch}")
    endforeach()
    find_path(RUNE_WEBVIEW2_INCLUDE_DIR
        NAMES WebView2.h
        HINTS ${_wv2_inc_hints}
    )
    find_file(RUNE_WEBVIEW2_LIB
        NAMES WebView2LoaderStatic.lib
        HINTS ${_wv2_lib_hints}
    )
    if(RUNE_WEBVIEW2_INCLUDE_DIR AND RUNE_WEBVIEW2_LIB)
        target_include_directories(soundshed_rune_bridge PRIVATE "${RUNE_WEBVIEW2_INCLUDE_DIR}")
        target_link_libraries(soundshed_rune_bridge PRIVATE "${RUNE_WEBVIEW2_LIB}")
        target_compile_definitions(soundshed_rune_bridge PRIVATE SOUNDSHED_RUNE_WEBVIEW2=1)
        message(STATUS "SoundshedRuneBridge: WebView2 enabled for in-app YouTube player")
    endif()
endif()

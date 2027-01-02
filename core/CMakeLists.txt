# SoundshedGuitarCore — Shared framework-agnostic library
# Consumed by the JUCE host project via add_subdirectory().

cmake_minimum_required(VERSION 3.22)

project(SoundshedGuitarCore LANGUAGES C CXX)
if(APPLE)
    enable_language(OBJCXX)
endif()

list(APPEND CMAKE_MODULE_PATH "${CMAKE_CURRENT_SOURCE_DIR}/cmake")

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

if(MSVC)
    set(CMAKE_MSVC_RUNTIME_LIBRARY "MultiThreaded$<$<CONFIG:Debug>:Debug>")
    add_compile_options("$<$<COMPILE_LANGUAGE:CXX>:/MP>")
endif()

# ---------------------------------------------------------------------------
# Options — defaults assume the consumer provides these dependencies.
# Standalone core builds fetch deps by default; JUCE overrides this explicitly.
# ---------------------------------------------------------------------------
if(PROJECT_IS_TOP_LEVEL)
    option(GUITARFX_CORE_FETCH_DEPS "Fetch third-party dependencies automatically" ON)
else()
    option(GUITARFX_CORE_FETCH_DEPS "Fetch third-party dependencies automatically" OFF)
endif()
option(GUITARFX_CORE_BUILD_TESTS "Build core unit tests" OFF)
option(GUITARFX_OPTIMISE_NAM_IN_DEBUG "Build the fetched NAM core optimised in Debug too (off to step through it)" ON)
# arm64 builds run NAM models on the fused WaveNet's NEON kernel wherever their shape allows. It
# measured 1.1-2.4x the NAM core on Apple silicon, 1.5-2.4x on arm64 Linux and 2.3-6.6x on Windows on
# ARM (.github/workflows/fused-benchmark.yml, 2026-10-19). Off runs every model on the NAM core, as
# before the fused pass.
option(GUITARFX_FUSED_WAVENET_NEON "Run NAM models on the fused WaveNet's NEON kernel on arm64" ON)
option(GUITARFX_CORE_ENABLE_WASM_EFFECTS "Build the generic WASM effect host" ON)
option(GUITARFX_CORE_ENABLE_STEM_SEPARATION "Build the local Demucs stem separation engine for the Practice Tool" ON)
# The web UI bundle (core/ui, built with npm) is for the WebView product; a product with a native UI
# (Nano Q) has no use for it and turns this off.
option(GUITARFX_CORE_BUILD_WEB_UI "Build the web UI bundle in core/ui with npm, when npm is found" ON)
# Declares GUITARFX_CORE_SIMD_LEVEL (avx2/avx/sse2), the deprecated
# GUITARFX_CORE_ENABLE_AVX2 shim, and guitarfx_apply_simd_arch_flags().
include("${CMAKE_CURRENT_LIST_DIR}/cmake/GuitarfxSimdLevel.cmake")

# Windows ARM64EC, the build an ARM64EC host loads (REAPER's Windows ARM build is one, and cannot
# load a pure ARM64 plugin). Wasmtime publishes no arm64ec C API bundle, and its aarch64-windows
# one is pure ARM64 objects, which an ARM64EC link rejects, so the generic WASM effect host is
# unavailable there, as on Android and iOS.
if(MSVC AND CMAKE_GENERATOR_PLATFORM STREQUAL "ARM64EC" AND GUITARFX_CORE_ENABLE_WASM_EFFECTS)
    set(GUITARFX_CORE_ENABLE_WASM_EFFECTS OFF CACHE BOOL "Build the generic WASM effect host" FORCE)
    message(STATUS "Windows ARM64EC build detected; disabling WASM effects (no Wasmtime C API bundle for arm64ec).")
endif()

function(guitarfx_apply_release_optimizations target_name)
    if(MSVC)
        target_compile_options(${target_name} PRIVATE
            $<$<CONFIG:Release>:/Ox>
            $<$<CONFIG:RelWithDebInfo>:/Ox>
            $<$<CONFIG:Release>:/fp:fast>
            $<$<CONFIG:RelWithDebInfo>:/fp:fast>)
    else()
        target_compile_options(${target_name} PRIVATE
            $<$<CONFIG:Release>:-O3>
            $<$<CONFIG:RelWithDebInfo>:-O3>
            $<$<CONFIG:Release>:-ffast-math>
            $<$<CONFIG:RelWithDebInfo>:-ffast-math>)
    endif()

    # Dispatches on platform and architecture internally.
    guitarfx_apply_simd_arch_flags(${target_name} PRIVATE)
endfunction()

function(guitarfx_disable_linux_gnu_unique target_name)
    if(CMAKE_SYSTEM_NAME STREQUAL "Linux")
        target_compile_options(${target_name} PRIVATE
            $<$<COMPILE_LANG_AND_ID:CXX,GNU>:-fno-gnu-unique>)
    endif()
endfunction()

function(guitarfx_enforce_nam_a2_fast target_name)
    if(NOT TARGET ${target_name})
        return()
    endif()

    get_target_property(_guitarfx_nam_imported ${target_name} IMPORTED)
    if(_guitarfx_nam_imported)
        set_property(TARGET ${target_name} APPEND PROPERTY
            INTERFACE_COMPILE_DEFINITIONS NAM_ENABLE_A2_FAST=1)
    else()
        target_compile_definitions(${target_name} PUBLIC NAM_ENABLE_A2_FAST=1)
    endif()
endfunction()

function(guitarfx_get_wasmtime_bundle out_platform out_archive_ext out_static_lib)
    if(WIN32)
        # The generator platform, else the compiler's target. Not CMAKE_SYSTEM_PROCESSOR: under
        # Ninja that is the host's (AMD64) even in a 32-bit MSVC environment.
        guitarfx_detect_windows_arch(_guitarfx_wasmtime_arch)
    elseif(APPLE)
        set(_guitarfx_wasmtime_arch "${CMAKE_OSX_ARCHITECTURES}")
        if(NOT _guitarfx_wasmtime_arch)
            set(_guitarfx_wasmtime_arch "${CMAKE_SYSTEM_PROCESSOR}")
        endif()
        if(_guitarfx_wasmtime_arch MATCHES ";")
            message(FATAL_ERROR "A universal macOS build takes one Wasmtime bundle per architecture; see the universal path below.")
        endif()
    elseif(CMAKE_SYSTEM_NAME STREQUAL "Linux")
        set(_guitarfx_wasmtime_arch "${CMAKE_SYSTEM_PROCESSOR}")
    else()
        message(FATAL_ERROR "WASM effects are only supported on Windows, macOS, and Linux.")
    endif()

    string(TOLOWER "${_guitarfx_wasmtime_arch}" _guitarfx_wasmtime_arch)

    if(WIN32)
        set(_guitarfx_wasmtime_ext "zip")
        set(_guitarfx_wasmtime_lib "lib/wasmtime.lib")
        if(_guitarfx_wasmtime_arch MATCHES "^(x64|amd64|x86_64)$")
            set(_guitarfx_wasmtime_platform "x86_64-windows")
        elseif(_guitarfx_wasmtime_arch MATCHES "^(arm64|aarch64)$")
            # Not arm64ec: this bundle is pure ARM64 objects (see the ARM64EC note above).
            set(_guitarfx_wasmtime_platform "aarch64-windows")
        elseif(_guitarfx_wasmtime_arch MATCHES "^(win32|x86|i386|i686)$")
            # 32-bit Windows: Wasmtime publishes an i686 C API bundle (an older note here said not).
            set(_guitarfx_wasmtime_platform "i686-windows")
        else()
            message(FATAL_ERROR "Unsupported Windows architecture for Wasmtime bundle: ${_guitarfx_wasmtime_arch}")
        endif()
    elseif(APPLE)
        set(_guitarfx_wasmtime_ext "tar.xz")
        set(_guitarfx_wasmtime_lib "lib/libwasmtime.a")
        if(_guitarfx_wasmtime_arch MATCHES "^(x86_64|amd64)$")
            set(_guitarfx_wasmtime_platform "x86_64-macos")
        elseif(_guitarfx_wasmtime_arch MATCHES "^(arm64|aarch64)$")
            set(_guitarfx_wasmtime_platform "aarch64-macos")
        else()
            message(FATAL_ERROR "Unsupported macOS architecture for Wasmtime bundle: ${_guitarfx_wasmtime_arch}")
        endif()
    else()
        set(_guitarfx_wasmtime_ext "tar.xz")
        set(_guitarfx_wasmtime_lib "lib/libwasmtime.a")
        if(_guitarfx_wasmtime_arch MATCHES "^(x86_64|amd64)$")
            set(_guitarfx_wasmtime_platform "x86_64-linux")
        elseif(_guitarfx_wasmtime_arch MATCHES "^(arm64|aarch64)$")
            set(_guitarfx_wasmtime_platform "aarch64-linux")
        else()
            message(FATAL_ERROR "Unsupported Linux architecture for Wasmtime bundle: ${_guitarfx_wasmtime_arch}")
        endif()
    endif()

    set(${out_platform} "${_guitarfx_wasmtime_platform}" PARENT_SCOPE)
    set(${out_archive_ext} "${_guitarfx_wasmtime_ext}" PARENT_SCOPE)
    set(${out_static_lib} "${_guitarfx_wasmtime_lib}" PARENT_SCOPE)
endfunction()

# Downloads one Wasmtime C API bundle (pinned by its SHA-256 in
# _guitarfx_wasmtime_sha256_<platform>) as FetchContent's <name>, and returns the folder in it
# that holds include/ and <static_lib>: the archive puts them one level down.
function(guitarfx_fetch_wasmtime_bundle name platform archive_ext static_lib out_root)
    FetchContent_Declare(${name}
        URL "https://github.com/bytecodealliance/wasmtime/releases/download/v${GUITARFX_WASMTIME_VERSION}/wasmtime-v${GUITARFX_WASMTIME_VERSION}-${platform}-c-api.${archive_ext}"
        URL_HASH "SHA256=${_guitarfx_wasmtime_sha256_${platform}}"
        DOWNLOAD_EXTRACT_TIMESTAMP TRUE)

    if(POLICY CMP0169)
        cmake_policy(PUSH)
        cmake_policy(SET CMP0169 OLD)
    endif()

    FetchContent_GetProperties(${name})
    if(NOT ${name}_POPULATED)
        FetchContent_Populate(${name})
    endif()

    if(POLICY CMP0169)
        cmake_policy(POP)
    endif()

    set(_root "${${name}_SOURCE_DIR}")
    if(NOT EXISTS "${_root}/include" OR NOT EXISTS "${_root}/${static_lib}")
        file(GLOB _children LIST_DIRECTORIES TRUE "${${name}_SOURCE_DIR}/*")
        foreach(_child IN LISTS _children)
            if(IS_DIRECTORY "${_child}" AND EXISTS "${_child}/include" AND EXISTS "${_child}/${static_lib}")
                set(_root "${_child}")
                break()
            endif()
        endforeach()
    endif()

    if(NOT EXISTS "${_root}/include" OR NOT EXISTS "${_root}/${static_lib}")
        message(FATAL_ERROR "Unable to locate the Wasmtime C API bundle contents under ${${name}_SOURCE_DIR}")
    endif()

    set(${out_root} "${_root}" PARENT_SCOPE)
endfunction()

# ---------------------------------------------------------------------------
# Dependencies
# ---------------------------------------------------------------------------

# nlohmann/json — consumer usually provides this
if(NOT TARGET nlohmann_json::nlohmann_json AND GUITARFX_CORE_FETCH_DEPS)
    include(FetchContent)
    FetchContent_Declare(nlohmann_json
        GIT_REPOSITORY https://github.com/nlohmann/json.git
        GIT_TAG v3.12.0)
    FetchContent_MakeAvailable(nlohmann_json)
endif()

# Signalsmith headers — consumer may set these variables before add_subdirectory()
if(NOT DEFINED signalsmith_linear_SOURCE_DIR AND GUITARFX_CORE_FETCH_DEPS)
    include(FetchContent)
    FetchContent_Declare(signalsmith_linear
        # Pinned to release 0.6.6 (2026-10-21), the version Signalsmith Stretch's main pins: bug
        # fixes in linear.h, stft.h and the Accelerate and IPP backends over 0.6.4, which freed
        # Temporary's buffer on destruction; only Linear::reserve() allocates that buffer, and
        # nothing here calls it. Bump deliberately (tools/check-dependency-pins.mjs --upstream).
        GIT_REPOSITORY https://github.com/Signalsmith-Audio/linear.git
        GIT_TAG 7bb1c8f36794d6980080ce817c91f8da8fe56a66)
    FetchContent_MakeAvailable(signalsmith_linear)
endif()

if(NOT DEFINED signalsmith_stretch_SOURCE_DIR AND GUITARFX_CORE_FETCH_DEPS)
    include(FetchContent)
    FetchContent_Declare(signalsmith_stretch
        # Pinned to main as of 2026-10-22 (1.4.0 and its bump to Linear 0.6.6).
        GIT_REPOSITORY https://github.com/Signalsmith-Audio/signalsmith-stretch.git
        GIT_TAG 88061fd4eda56a2353c5d65c74aa3f4ccf76f9da)
    FetchContent_MakeAvailable(signalsmith_stretch)
endif()

if((NOT DEFINED stftpitchshift_SOURCE_DIR OR NOT EXISTS "${stftpitchshift_SOURCE_DIR}/cpp/StftPitchShift/STFT.h")
   AND GUITARFX_CORE_FETCH_DEPS)
    include(FetchContent)
    # Only its headers are used (below), so its own project, a library, a command-line
    # tool and examples, is never added: SOURCE_SUBDIR names a directory with no
    # CMakeLists.txt, which leaves FetchContent fetching the sources and nothing more.
    # Adding it also broke the iOS configure, where an executable is a bundle and the
    # tool's install() gives no bundle destination.
    FetchContent_Declare(stftpitchshift
        # Pinned to main as of 2026-10-18: v2.0 and its fixes for edge cases, DC interpolation
        # and the cepstral defaults (upstream #58, #60).
        GIT_REPOSITORY https://github.com/jurihock/stftPitchShift.git
        GIT_TAG 70c96db087458f8631edbc1bb4068d42ea5b52cc
        SOURCE_SUBDIR cpp/StftPitchShift/headers-only)
    FetchContent_MakeAvailable(stftpitchshift)
endif()

# miniz — required for startup factory preset archive support (.preset/.presets)
if(NOT TARGET guitarfx_miniz)
    include(FetchContent)
    FetchContent_Declare(guitarfx_miniz_src
        GIT_REPOSITORY https://github.com/richgel999/miniz.git
        GIT_TAG 3.1.2)

    if(POLICY CMP0169)
        cmake_policy(PUSH)
        cmake_policy(SET CMP0169 OLD)
    endif()

    FetchContent_GetProperties(guitarfx_miniz_src)
    if(NOT guitarfx_miniz_src_POPULATED)
        FetchContent_Populate(guitarfx_miniz_src)
    endif()

    if(POLICY CMP0169)
        cmake_policy(POP)
    endif()

    # Write through a temporary so reconfiguring does not bump miniz_export.h's mtime
    # and force guitarfx_miniz and archive TUs to recompile on no-op builds.
    set(_miniz_export_h "${guitarfx_miniz_src_SOURCE_DIR}/miniz_export.h")
    file(WRITE "${_miniz_export_h}.new" "#ifndef MINIZ_EXPORT\n#define MINIZ_EXPORT\n#endif\n")
    file(COPY_FILE "${_miniz_export_h}.new" "${_miniz_export_h}" ONLY_IF_DIFFERENT)
    file(REMOVE "${_miniz_export_h}.new")

    add_library(guitarfx_miniz STATIC
        "${guitarfx_miniz_src_SOURCE_DIR}/miniz.c"
        "${guitarfx_miniz_src_SOURCE_DIR}/miniz_tdef.c"
        "${guitarfx_miniz_src_SOURCE_DIR}/miniz_tinfl.c"
        "${guitarfx_miniz_src_SOURCE_DIR}/miniz_zip.c")
    set_target_properties(guitarfx_miniz PROPERTIES
        POSITION_INDEPENDENT_CODE ON)
    target_include_directories(guitarfx_miniz PUBLIC
        "${guitarfx_miniz_src_SOURCE_DIR}")
endif()

# SQLite — backing store for all app-owned JSON documents (settings, presets,
# resource index, blends, layouts, riffs). Content files (.nam/.wav/.wasm) stay
# on disk; only their metadata lives here. Official amalgamation, pinned by hash.
if(NOT TARGET guitarfx_sqlite)
    include(FetchContent)
    FetchContent_Declare(guitarfx_sqlite_src
        URL https://sqlite.org/2026/sqlite-amalgamation-3540100.zip
        # SQLite publishes SHA3-256 (sqlite.org/download.html).
        URL_HASH SHA3_256=92281c86e2957f9b9305890f9ac04204caa7b677cc868dc326d942689df28e30
        DOWNLOAD_EXTRACT_TIMESTAMP FALSE)

    if(POLICY CMP0169)
        cmake_policy(PUSH)
        cmake_policy(SET CMP0169 OLD)
    endif()

    FetchContent_GetProperties(guitarfx_sqlite_src)
    if(NOT guitarfx_sqlite_src_POPULATED)
        FetchContent_Populate(guitarfx_sqlite_src)
    endif()

    if(POLICY CMP0169)
        cmake_policy(POP)
    endif()

    add_library(guitarfx_sqlite STATIC "${guitarfx_sqlite_src_SOURCE_DIR}/sqlite3.c")
    set_target_properties(guitarfx_sqlite PROPERTIES POSITION_INDEPENDENT_CODE ON)
    target_include_directories(guitarfx_sqlite PUBLIC "${guitarfx_sqlite_src_SOURCE_DIR}")

    # Trim the build to what the store actually uses. JSON1 and FTS/RTREE are
    # left at their defaults (JSON1 is built in and we rely on json_extract for
    # ad-hoc queries without ever adding columns); the rest is dead weight in a
    # plugin binary.
    # PRIVATE: they configure sqlite3.c itself. Two also hide declarations in sqlite3.h
    # (deprecated calls, load_extension) that the store never uses. As PUBLIC they reached the
    # core's precompiled header, and every test that reuses it warned (C4651) once per define
    # that its own compile lacked.
    target_compile_definitions(guitarfx_sqlite PRIVATE
        SQLITE_THREADSAFE=1              # serialized: several plugin instances per process
        SQLITE_DEFAULT_MEMSTATUS=0
        SQLITE_DQS=0                     # reject double-quoted string literals
        SQLITE_LIKE_DOESNT_MATCH_BLOBS
        SQLITE_MAX_EXPR_DEPTH=0
        SQLITE_OMIT_DEPRECATED
        SQLITE_OMIT_SHARED_CACHE
        SQLITE_OMIT_LOAD_EXTENSION
        SQLITE_OMIT_AUTOINIT
        SQLITE_USE_ALLOCA)

    if(MSVC)
        target_compile_options(guitarfx_sqlite PRIVATE /wd4996 /wd4244 /wd4267)
    endif()
endif()

# minimp3 — single-header MP3 decoder used by AudioDecoder for riff/demo audio import
if(NOT TARGET guitarfx_minimp3)
    include(FetchContent)
    FetchContent_Declare(guitarfx_minimp3_src
        # Pinned to master as of 2026-12-31: the Huffman reader no longer reads past the end of a
        # malformed frame, and seeking and truncated files are handled.
        GIT_REPOSITORY https://github.com/lieff/minimp3.git
        GIT_TAG e73087afd1ffbdb66ae22598d419fee8ec667163)

    if(POLICY CMP0169)
        cmake_policy(PUSH)
        cmake_policy(SET CMP0169 OLD)
    endif()

    FetchContent_GetProperties(guitarfx_minimp3_src)
    if(NOT guitarfx_minimp3_src_POPULATED)
        FetchContent_Populate(guitarfx_minimp3_src)
    endif()

    if(POLICY CMP0169)
        cmake_policy(POP)
    endif()

    add_library(guitarfx_minimp3 INTERFACE)
    target_include_directories(guitarfx_minimp3 INTERFACE
        "${guitarfx_minimp3_src_SOURCE_DIR}")

    # minimp3's NEON SIMD code uses aggregate initializers that MSVC ARM64 rejects
    # with C2078 ("too many initializers").  Disabling SIMD avoids the error while
    # keeping the decoder fully functional (SIMD is an optional optimization).
    if(MSVC AND CMAKE_GENERATOR_PLATFORM MATCHES "^ARM64(EC)?$")
        target_compile_definitions(guitarfx_minimp3 INTERFACE MINIMP3_NO_SIMD)
    endif()

    # MSVC ARM64EC predefines __ARM_ARCH but not _M_ARM64, which minimp3 reads as 32-bit ARM and
    # answers with GCC inline assembly (C4430 and friends). __ARM_ARCH_6M__ is the header's own
    # switch for "no ARMv6 clip instruction", and leaves the portable C path.
    if(MSVC AND CMAKE_GENERATOR_PLATFORM STREQUAL "ARM64EC")
        target_compile_definitions(guitarfx_minimp3 INTERFACE __ARM_ARCH_6M__)
    endif()
endif()

# Wasmtime C API — embedded WebAssembly runtime used by the generic WASM effect host
if(GUITARFX_CORE_ENABLE_WASM_EFFECTS AND NOT TARGET guitarfx_wasmtime)
    include(FetchContent)
    # Wasmtime runs modules shared by other people, so stay on a supported line: 48 is the LTS
    # (security fixes until 2028-08). Bumping the version means new hashes below; GitHub lists
    # each asset's SHA-256: gh api repos/bytecodealliance/wasmtime/releases/tags/v<ver>
    set(GUITARFX_WASMTIME_VERSION "48.0.12")
    set(_guitarfx_wasmtime_sha256_x86_64-windows "80895ddec6efef0d59efb3ea0cb5faac0d726d3c48f7e7fe800d0820bfbbfbdd")
    set(_guitarfx_wasmtime_sha256_aarch64-windows "8c16880f75e37093aea412f34b2464ff968a712bef676f07ac1b02e6ce6a9ab6")
    set(_guitarfx_wasmtime_sha256_i686-windows "1a8ab6844e7a620c152891a75640c9e058217db30ba2337083e9a9eab0810e36")
    set(_guitarfx_wasmtime_sha256_x86_64-macos "6003b71bfc41a1bc9ca327e14c45236206438ff8f2124c0b8a9d5ad8bbbfa3ee")
    set(_guitarfx_wasmtime_sha256_aarch64-macos "68d78134443917d4b57c32c5c899f48a78d0c0916c82f12e448ee52ada45876d")
    set(_guitarfx_wasmtime_sha256_x86_64-linux "90dc896b79480ac4725cad43cb2a3b9173eaf7501e3bdae919dc1c285723455c")
    set(_guitarfx_wasmtime_sha256_aarch64-linux "2c2407ed739838156898a7b07f66ff79785a50ecf05340e942b3ea5f29057423")

    # Wasmtime publishes one C API bundle per architecture. A universal macOS build
    # (CMAKE_OSX_ARCHITECTURES "arm64;x86_64", as the released app is) takes both and joins
    # their static libraries with lipo, so WASM effects work on Apple Silicon and Intel alike;
    # the headers are the same in both. Any other build takes its own architecture's bundle.
    if(APPLE AND CMAKE_OSX_ARCHITECTURES MATCHES ";")
        set(_guitarfx_wasmtime_slices "")
        set(_guitarfx_wasmtime_include "")

        foreach(_guitarfx_wasmtime_osx_arch IN LISTS CMAKE_OSX_ARCHITECTURES)
            if(_guitarfx_wasmtime_osx_arch MATCHES "^(x86_64|amd64)$")
                set(_guitarfx_wasmtime_slice_platform "x86_64-macos")
            elseif(_guitarfx_wasmtime_osx_arch MATCHES "^(arm64|aarch64)$")
                set(_guitarfx_wasmtime_slice_platform "aarch64-macos")
            else()
                message(FATAL_ERROR "Unsupported macOS architecture for Wasmtime bundle: ${_guitarfx_wasmtime_osx_arch}")
            endif()

            string(REPLACE "-" "_" _guitarfx_wasmtime_slice_name "guitarfx_wasmtime_${_guitarfx_wasmtime_slice_platform}_src")
            guitarfx_fetch_wasmtime_bundle(${_guitarfx_wasmtime_slice_name} "${_guitarfx_wasmtime_slice_platform}"
                "tar.xz" "lib/libwasmtime.a" _guitarfx_wasmtime_slice_root)
            list(APPEND _guitarfx_wasmtime_slices "${_guitarfx_wasmtime_slice_root}/lib/libwasmtime.a")

            if(NOT _guitarfx_wasmtime_include)
                set(_guitarfx_wasmtime_include "${_guitarfx_wasmtime_slice_root}/include")
            endif()
        endforeach()

        # Joined once per version and set of architectures: the inputs are pinned by their hashes.
        string(REPLACE ";" "-" _guitarfx_wasmtime_arch_tag "${CMAKE_OSX_ARCHITECTURES}")
        set(_guitarfx_wasmtime_universal_dir
            "${CMAKE_BINARY_DIR}/wasmtime-v${GUITARFX_WASMTIME_VERSION}-${_guitarfx_wasmtime_arch_tag}")
        set(_guitarfx_wasmtime_library "${_guitarfx_wasmtime_universal_dir}/libwasmtime.a")

        if(NOT EXISTS "${_guitarfx_wasmtime_library}")
            file(MAKE_DIRECTORY "${_guitarfx_wasmtime_universal_dir}")
            execute_process(
                COMMAND lipo -create ${_guitarfx_wasmtime_slices} -output "${_guitarfx_wasmtime_library}"
                RESULT_VARIABLE _guitarfx_wasmtime_lipo_result
                ERROR_VARIABLE _guitarfx_wasmtime_lipo_error)

            if(NOT _guitarfx_wasmtime_lipo_result EQUAL 0)
                file(REMOVE "${_guitarfx_wasmtime_library}")
                message(FATAL_ERROR "Could not join the Wasmtime libraries into a universal one: ${_guitarfx_wasmtime_lipo_error}")
            endif()
        endif()
    else()
        guitarfx_get_wasmtime_bundle(_guitarfx_wasmtime_platform _guitarfx_wasmtime_ext _guitarfx_wasmtime_static_lib)
        guitarfx_fetch_wasmtime_bundle(guitarfx_wasmtime_src "${_guitarfx_wasmtime_platform}"
            "${_guitarfx_wasmtime_ext}" "${_guitarfx_wasmtime_static_lib}" _guitarfx_wasmtime_root)
        set(_guitarfx_wasmtime_library "${_guitarfx_wasmtime_root}/${_guitarfx_wasmtime_static_lib}")
        set(_guitarfx_wasmtime_include "${_guitarfx_wasmtime_root}/include")
    endif()

    add_library(guitarfx_wasmtime STATIC IMPORTED GLOBAL)
    set_target_properties(guitarfx_wasmtime PROPERTIES
        IMPORTED_LOCATION "${_guitarfx_wasmtime_library}"
        INTERFACE_INCLUDE_DIRECTORIES "${_guitarfx_wasmtime_include}")

    if(WIN32)
        target_compile_definitions(guitarfx_wasmtime INTERFACE WASM_API_EXTERN= WASI_API_EXTERN=)
        target_link_libraries(guitarfx_wasmtime INTERFACE ws2_32 advapi32 userenv ntdll shell32 ole32 bcrypt)
    elseif(CMAKE_SYSTEM_NAME STREQUAL "Linux")
        target_link_libraries(guitarfx_wasmtime INTERFACE pthread dl m)
    endif()
endif()

# NeuralAmpModelerCore + Eigen (used by NAM effects)
if(GUITARFX_CORE_FETCH_DEPS AND NOT TARGET NeuralAmpModelerCore AND NOT TARGET nam)
    include(FetchContent)
    set(NAM_BUILD_TOOLS OFF CACHE BOOL "" FORCE)
    set(NAM_BUILD_TESTS OFF CACHE BOOL "" FORCE)
    FetchContent_Declare(NeuralAmpModelerCore
        # Pin the exact NAM-Oversampler core revision.  This adds time-scaled
        # temporal convolutions (SetTimeScale) while retaining the NAM API used
        # by Soundshed Guitar.
        GIT_REPOSITORY https://github.com/DLC86/NeuralAmpModelerCore.git
        GIT_TAG bea723b300e2dfe54f417c9e9f9d7f68b4a8f30d
        # Fixes the official core has and this fork does not; the patch lists them.
        PATCH_COMMAND ${CMAKE_COMMAND}
            -DPATCH=${CMAKE_CURRENT_SOURCE_DIR}/patches/nam-upstream-fixes.patch
            -P ${CMAKE_CURRENT_SOURCE_DIR}/../nanoq/ios/cmake/ApplyPatch.cmake)

    # This fork's top-level project always adds its command-line tools.  Only
    # populate the source here; the existing fallback below builds the NAM
    # library without pulling those executables into plugin builds.
    if(POLICY CMP0169)
        cmake_policy(PUSH)
        cmake_policy(SET CMP0169 OLD)
    endif()
    FetchContent_GetProperties(NeuralAmpModelerCore)
    if(NOT neuralampmodelercore_POPULATED)
        FetchContent_Populate(NeuralAmpModelerCore)
    endif()
    if(POLICY CMP0169)
        cmake_policy(POP)
    endif()

    FetchContent_GetProperties(NeuralAmpModelerCore SOURCE_DIR NAM_SOURCE_DIR BINARY_DIR NAM_BINARY_DIR)
    if(NOT DEFINED NeuralAmpModelerCore_SOURCE_DIR)
        set(NeuralAmpModelerCore_SOURCE_DIR "${NAM_SOURCE_DIR}" CACHE PATH "" FORCE)
    endif()

    # A FETCHCONTENT_SOURCE_DIR checkout is used as it is, without PATCH_COMMAND.
    if(DEFINED NeuralAmpModelerCore_SOURCE_DIR)
        file(READ "${NeuralAmpModelerCore_SOURCE_DIR}/NAM/wavenet/a2_fast.cpp" _nam_a2_fast)
        if(NOT _nam_a2_fast MATCHES "condition_dsp")
            message(WARNING "NeuralAmpModelerCore in ${NeuralAmpModelerCore_SOURCE_DIR} lacks "
                            "core/patches/nam-upstream-fixes.patch: some models will sound wrong.")
        endif()
        unset(_nam_a2_fast)
    endif()

    if(DEFINED NeuralAmpModelerCore_SOURCE_DIR)
        set(_nam_eigen_dest "${NeuralAmpModelerCore_SOURCE_DIR}/Dependencies/eigen")
        if(NOT EXISTS "${_nam_eigen_dest}/Eigen")
            set(_guitarfx_eigen_source "${CMAKE_CURRENT_SOURCE_DIR}/../Dependencies/eigen")
            if(NOT EXISTS "${_guitarfx_eigen_source}/Eigen")
                FetchContent_Declare(eigen
                    GIT_REPOSITORY https://gitlab.com/libeigen/eigen.git
                    GIT_TAG 5.0.1)
                FetchContent_MakeAvailable(eigen)
                set(_guitarfx_eigen_source "${eigen_SOURCE_DIR}")
            endif()
            if(EXISTS "${_guitarfx_eigen_source}/Eigen")
                file(MAKE_DIRECTORY "${_nam_eigen_dest}")
                file(COPY "${_guitarfx_eigen_source}/Eigen" "${_guitarfx_eigen_source}/unsupported" DESTINATION "${_nam_eigen_dest}")
            else()
                message(FATAL_ERROR "Eigen 5.0.1 is required by NeuralAmpModelerCore but could not be located.")
            endif()
        endif()
    endif()

    if(NOT TARGET NeuralAmpModelerCore AND NOT TARGET nam AND DEFINED NeuralAmpModelerCore_SOURCE_DIR)
        # Its own directory scope, so its Debug build can be optimised; see the file.
        add_subdirectory("${CMAKE_CURRENT_SOURCE_DIR}/cmake/NeuralAmpModelerCore"
                         "${CMAKE_CURRENT_BINARY_DIR}/NeuralAmpModelerCore")
    endif()
endif()

# Stateful anti-aliasing resampler used by NAM-Oversampler.  Populate it as a
# header-only source dependency rather than adding its standalone tools project.
# The core builds against a copy with local fixes; when bumping the pin, check
# them in cmake/GuitarfxAudioDSPTools.cmake.
if(GUITARFX_CORE_FETCH_DEPS)
    include(FetchContent)
    FetchContent_Declare(nam_oversampler_audio_dsp_tools
        GIT_REPOSITORY https://github.com/DLC86/AudioDSPTools.git
        GIT_TAG 63bdfc9db16cb45da8f1dcb3af4c572286753dde)

    if(POLICY CMP0169)
        cmake_policy(PUSH)
        cmake_policy(SET CMP0169 OLD)
    endif()

    FetchContent_GetProperties(nam_oversampler_audio_dsp_tools)
    if(NOT nam_oversampler_audio_dsp_tools_POPULATED)
        FetchContent_Populate(nam_oversampler_audio_dsp_tools)
    endif()

    if(POLICY CMP0169)
        cmake_policy(POP)
    endif()
endif()

# Local Demucs v4 (HTDemucs 6-stem) source separation library (MIT, C++17 + Eigen).
# Populate sources only; we compile its 8 src/*.cpp files in cmake/Demucs without its CLI/test deps.
if(GUITARFX_CORE_ENABLE_STEM_SEPARATION AND GUITARFX_CORE_FETCH_DEPS AND NOT DEFINED demucs_cpp_SOURCE_DIR)
    include(FetchContent)
    FetchContent_Declare(demucs_cpp
        GIT_REPOSITORY https://github.com/sevagh/demucs.cpp.git
        GIT_TAG 4edae497a114de1ccb17ac9b4a2b8fc0144714d7)

    if(POLICY CMP0169)
        cmake_policy(PUSH)
        cmake_policy(SET CMP0169 OLD)
    endif()

    FetchContent_GetProperties(demucs_cpp)
    if(NOT demucs_cpp_POPULATED)
        FetchContent_Populate(demucs_cpp)
    endif()

    if(POLICY CMP0169)
        cmake_policy(POP)
    endif()
endif()

# Ensure fast A2 WaveNet path is always enabled for whichever NAM core target is present.
guitarfx_enforce_nam_a2_fast(NeuralAmpModelerCore)
guitarfx_enforce_nam_a2_fast(nam)

# ---------------------------------------------------------------------------
# Source files
# ---------------------------------------------------------------------------
set(GUITARFX_CORE_ROOT "${CMAKE_CURRENT_SOURCE_DIR}")

set(GUITARFX_CORE_SOURCES
    # Host interface & controller
    src/PluginController.h
    src/PluginController.cpp
    src/MessageDispatcher.h
    src/MessageDispatcher.cpp
    src/MessageHandlerRegistry.h
    src/MessageHandlerRegistry.cpp
    src/IPluginHost.h
    src/UiBridge.h
    src/UiBridge.cpp
    src/dispatcher/MessageDispatchState.cpp
    src/dispatcher/MessageDispatchSettings.cpp
    src/dispatcher/MessageDispatchParameters.cpp
    src/dispatcher/MessageDispatchPresetsResources.cpp
    src/dispatcher/MessageDispatchSignalPath.cpp
    src/dispatcher/MessageDispatchMixer.cpp
    src/dispatcher/MessageDispatchLibraryComposite.cpp
    src/dispatcher/MessageDispatchAutomation.cpp
    src/dispatcher/MessageDispatchPresetEdits.cpp
    src/controller/ControlSurfaceQueue.h
    src/controller/ControlSurfaceQueue.cpp
    src/controller/ControllerDisplayFeed.h
    src/controller/ControllerDisplayFeed.cpp
    src/controller/SetlistMidiOut.h
    src/controller/SetlistMidiOut.cpp
    src/controller/DemoPreviewService.h
    src/controller/DemoPreviewService.cpp
    src/controller/HostStateRelay.h
    src/controller/HostStateRelay.cpp
    src/controller/PracticeToolService.h
    src/controller/PracticeToolService.cpp
    src/controller/LooperService.h
    src/controller/LooperService.cpp
    src/controller/LooperServiceMessages.cpp
    src/controller/LooperServiceProjects.cpp
    src/controller/LooperServiceExport.cpp
    src/controller/LooperServiceRetone.cpp
    src/controller/LooperRender.h
    src/controller/LooperRender.cpp
    src/controller/PluginControllerLooper.cpp
    src/controller/LooperProjectFiles.h
    src/controller/LooperProjectFiles.cpp
    src/controller/LooperWorker.h
    src/controller/AutoRecordBuffer.h
    src/controller/AutoRecordBuffer.cpp
    src/controller/BarCut.h
    src/controller/AutoRecordService.h
    src/controller/AutoRecordService.cpp
    src/controller/PluginControllerAutoRecord.cpp
    src/controller/RiffRecorder.h
    src/controller/RiffRecorder.cpp
    src/controller/RiffTake.h
    src/controller/PracticeToolServiceRender.cpp
    src/controller/PracticeToolServiceMessages.cpp
    src/controller/MetronomeService.h
    src/controller/MetronomeService.cpp
    src/controller/MetronomeServiceRender.cpp
    src/controller/MetronomeClickLibrary.h
    src/controller/MetronomeClickLibrary.cpp
    src/controller/SignalTestService.h
    src/controller/SignalTestService.cpp
    src/controller/TunerService.h
    src/controller/TunerService.cpp
    src/controller/ScaleGuideMessages.h
    src/controller/ScaleGuideMessages.cpp
    src/controller/PracticeTabMessages.h
    src/controller/PracticeTabMessages.cpp
    src/controller/Tone3000OAuthService.h
    src/controller/Tone3000OAuthService.cpp
    src/controller/RemoteContentService.h
    src/controller/RemoteContentService.cpp
    src/controller/RemoteContentServiceCommunity.cpp
    src/controller/RemoteContentServiceModels.cpp
    src/controller/UiBackendService.h
    src/controller/UiBackendService.cpp
    src/controller/UiBackendAutomationPractice.cpp
    src/controller/UiBackendBlendLayout.h
    src/controller/UiBackendBlendLayout.cpp
    src/controller/ToneSharingBackendService.h
    src/controller/ToneSharingBackendService.cpp
    src/controller/RemoteDiscoveryBackendService.h
    src/controller/RemoteDiscoveryBackendService.cpp
    src/controller/PluginControllerUiBackend.cpp
    src/controller/GateLearnService.h
    src/controller/GateLearnService.cpp
    src/controller/TelemetryPublisher.h
    src/controller/TelemetryPublisher.cpp
    src/controller/ResourceFolderScanner.h
    src/controller/ResourceFolderScanner.cpp
    src/controller/LocalFolderIndexer.h
    src/controller/LocalFolderIndexer.cpp
    src/controller/LocalFolderIndexerScan.cpp
    src/controller/ResourceThumbnailService.h
    src/controller/ResourceThumbnailService.cpp
    src/controller/UiBackgroundService.h
    src/controller/UiBackgroundService.cpp
    src/controller/PresetLevelMeter.h
    src/controller/PresetLevelMeter.cpp
    src/controller/PluginControllerPresetLevel.cpp
    src/controller/PluginControllerMetronome.cpp
    src/controller/PluginControllerInputLevelling.cpp
    src/controller/PluginControllerHostState.cpp
    src/controller/PluginControllerStorage.cpp
    src/controller/PluginControllerSharedSync.cpp
    src/controller/PluginControllerDiagnostics.cpp
    src/controller/PluginControllerGlobalChain.cpp
    src/controller/PluginControllerNodeControl.cpp
    src/controller/PluginControllerTuner.cpp
    src/controller/PluginControllerSettings.cpp
    src/controller/PluginControllerArchiveImport.cpp
    src/controller/PluginControllerArchiveInstall.cpp
    src/controller/PluginControllerArchiveExport.cpp
    src/controller/PluginControllerTonePreview.cpp
    src/controller/PluginControllerPresetArchive.cpp
    src/controller/PluginControllerRiffs.cpp
    src/controller/PluginControllerRiffEdit.cpp
    src/controller/PluginControllerLayouts.cpp
    src/controller/PluginControllerAutomation.cpp
    src/controller/PluginControllerHostedPlugins.cpp
    src/controller/PluginControllerBroadcast.cpp
    src/controller/PluginControllerEffectPresets.cpp
    src/controller/PluginControllerEffectAnalysis.cpp
    src/controller/PluginControllerSignalPath.cpp
    src/controller/PluginControllerStomps.cpp
    src/controller/PluginControllerResources.cpp
    src/controller/PluginControllerResourceUsage.cpp
    src/controller/PluginControllerLocalIndex.cpp
    src/controller/PluginControllerResourceHealing.cpp
    src/controller/PluginControllerCustomEffects.cpp
    src/controller/PluginControllerCompositeEffects.cpp
    src/controller/PluginControllerPresets.cpp
    src/controller/PluginControllerPresetEdits.cpp
    src/controller/PluginControllerScenes.cpp
    src/controller/PluginControllerPresetFolders.cpp
    src/controller/PluginControllerSetlists.cpp
    src/controller/PluginControllerMixer.cpp
    src/controller/PluginControllerDemo.cpp
    src/controller/InputModePresentation.h
    src/controller/InputModePresentation.cpp
    src/controller/internal/BlendSupport.h
    src/controller/internal/BlendSupport.cpp
    src/controller/internal/ControllerUtils.h
    src/controller/internal/ControllerUtils.cpp
    src/controller/internal/PresetContentNames.h
    src/controller/internal/PresetContentNames.cpp
    src/controller/internal/EffectPresetArchiveSupport.h
    src/controller/internal/EffectPresetArchiveSupport.cpp
    src/controller/internal/HostedPluginSupport.h
    src/controller/internal/HostedPluginSupport.cpp
    src/controller/internal/LayoutSupport.h
    src/controller/internal/LayoutSupport.cpp
    src/controller/internal/LayoutArchiveSupport.h
    src/controller/internal/LayoutArchiveSupport.cpp
    src/controller/internal/LayoutImages.cpp
    src/controller/internal/LayoutText.h
    src/controller/internal/MetronomeSupport.h
    src/controller/internal/NamResourceMetadata.h
    src/controller/internal/NamResourceMetadata.cpp
    src/controller/internal/IrResourceCategory.h
    src/controller/internal/IrResourceCategory.cpp
    src/controller/internal/OfflineRenderSupport.h
    src/controller/internal/OfflineRenderSupport.cpp
    src/controller/internal/PresetArchiveSupport.h
    src/controller/internal/PresetArchiveSupport.cpp
    src/controller/internal/RemoteResourceRefs.cpp
    src/controller/internal/RemoteContentSupport.h
    src/controller/internal/ResourceSources.h
    src/controller/internal/ResourceSources.cpp
    src/controller/internal/ResourceTagSupport.h
    src/controller/internal/RiffSupport.h
    src/controller/internal/RiffSupport.cpp
    src/controller/internal/SettingsKeys.h
    src/controller/internal/SplitBranchSupport.h
    src/controller/internal/SplitBranchSupport.cpp

    # DSP core
    src/dsp/ChannelLayout.h
    src/dsp/EffectProcessor.h
    src/dsp/EffectRegistry.h
    src/dsp/EffectRegistry.cpp
    src/dsp/PitchTracker.cpp
    src/dsp/EffectParamSpec.h
    src/dsp/EffectAnalysis.h
    src/dsp/EffectAnalysis.cpp
    src/dsp/IrPairResponse.h
    src/dsp/IrPairResponse.cpp
    src/dsp/SignalGraphExecutor.h
    src/dsp/SignalGraphExecutor.cpp
    src/dsp/SignalGraphExecutorPlan.cpp
    src/dsp/MultiPresetMixer.h
    src/dsp/MultiPresetMixer.cpp
    src/dsp/DspReaper.h
    src/dsp/DspReaper.cpp
    src/dsp/RealtimeParallel.h
    src/dsp/RealtimeParallel.cpp
    src/dsp/GlobalChainEditor.h
    src/dsp/GlobalChainEditor.cpp
    src/dsp/GlobalChainEngine.h
    src/dsp/GlobalChainEngine.cpp
    src/dsp/MixerTelemetry.h
    src/dsp/MixerTelemetry.cpp
    src/dsp/TransportClock.h
    src/dsp/looper/LooperEngine.h
    src/dsp/looper/LooperEngineInternal.h
    src/dsp/looper/LooperEngine.cpp
    src/dsp/looper/LooperEngineActions.cpp
    src/dsp/looper/LooperEngineLayers.cpp
    src/dsp/looper/LooperEnginePlayback.cpp
    src/dsp/TunerEngine.h
    src/dsp/TunerEngine.cpp
    src/dsp/PresetInstance.h
    src/dsp/PresetInstance.cpp
    src/dsp/PresetVoicePool.h
    src/dsp/PresetVoicePool.cpp
    src/dsp/RealFFT.h
    src/dsp/RealtimeConvolver.h
    src/dsp/RealtimeConvolver.cpp
    src/dsp/RealtimeConvolverSpread.cpp
    src/dsp/HostNoteOutput.h
    src/dsp/SilenceSleepGate.h
    src/dsp/SimdFFT.h
    src/dsp/SpectrumTap.h
    src/dsp/SpectrumTap.cpp
    src/dsp/ChromaAnalyzer.h
    src/dsp/ChromaAnalyzer.cpp
    src/dsp/BlockSincResampler.h
    src/dsp/IRTypes.h
    src/dsp/IRWavLoader.h
    src/dsp/NAMFactoryForce.cpp
    src/dsp/BiquadFrequency.h
    src/dsp/BandMeter.h
    src/dsp/BiquadDesign.h
    src/dsp/LinkwitzRileyCrossover.h
    src/dsp/HalfBandIir.h
    src/dsp/LinearRamp.h
    src/dsp/Loudness.h
    src/dsp/Loudness.cpp
    src/dsp/LoudnessTap.h
    src/dsp/LoudnessTap.cpp
    src/dsp/ImpulseResponseAnalysis.h
    src/dsp/NamModelCache.h
    src/dsp/NamModelCache.cpp

    # SIMD optimizations
    src/dsp/simd/SimdMath.h
    src/dsp/simd/OptimizedActivations.h
    src/dsp/simd/Benchmark.h

    # Effect processors
    src/dsp/effects/BuiltinEffects.h
    src/dsp/effects/GainEffect.h
    src/dsp/effects/NoiseGateEffect.h
    src/dsp/effects/NoiseGateLearn.h
    src/dsp/effects/MultibandGateEffect.h
    src/dsp/effects/MultibandGateSupport.h
    src/dsp/effects/MultibandCompressorEffect.h
    src/dsp/effects/MultibandCompressorSupport.h
    src/dsp/effects/MultibandDistortionEffect.h
    src/dsp/effects/MultibandDistortionSupport.h
    src/dsp/effects/ParametricEQEffect.h
    src/dsp/effects/DelayEffect.h
    src/dsp/effects/ReverbEffect.h
    src/dsp/effects/SpringReverbEffect.h
    src/dsp/reverb/ReverbBlocks.h
    src/dsp/reverb/FdnTank.h
    src/dsp/reverb/VerbalParams.h
    src/dsp/reverb/VerbalStages.h
    src/dsp/reverb/VerbalSpring.h
    src/dsp/reverb/VerbalEngine.h
    src/dsp/reverb/VerbalVoicings.h
    src/dsp/reverb/VerbalPresets.h
    src/dsp/reverb/VerbalEffect.h
    src/dsp/reverb/PlateReverbEffect.h
    src/dsp/reverb/HallReverbEffect.h
    src/dsp/reverb/LoFiReverbEffect.h
    src/dsp/reverb/ReverseReverbEffect.h
    src/dsp/effects/CompressorEffect.h
    src/dsp/effects/LimiterEffect.h
    src/dsp/effects/OptimizedNAMAmpEffect.h
    src/dsp/effects/MultiModelNAMAmpEffect.h
    src/dsp/effects/IRCabEffect.h
    src/dsp/effects/IRReverbEffect.h
    src/dsp/effects/SimpleCabEffect.h
    src/dsp/effects/SimpleCabVoicing.h
    src/dsp/effects/SimpleCabMatch.h
    src/dsp/effects/SpeakerDrive.h
    src/dsp/effects/DriveStages.h
    src/dsp/effects/DrivePedal.h
    src/dsp/effects/DriveLegacyMigration.h
    src/dsp/effects/OverdriveEffect.h
    src/dsp/effects/DistortionEffect.h
    src/dsp/effects/FuzzEffect.h
    src/dsp/effects/BuiltinAmpEffect.h
    src/dsp/effects/BuiltinAmpOversampling.h
    src/dsp/effects/BuiltinAmpFilters.h
    src/dsp/effects/BuiltinAmpChunk.h
    src/dsp/effects/BuiltinAmpRender.h
    src/dsp/effects/BuiltinAmpVoicing.h
    src/dsp/effects/ChorusEffect.h
    src/dsp/effects/FlangerEffect.h
    src/dsp/effects/PhaserEffect.h
    src/dsp/effects/TremoloEffect.h
    src/dsp/effects/WahEffect.h
    src/dsp/effects/WahLegacyMigration.h
    src/dsp/effects/OctaveEffect.h
    src/dsp/effects/PitchShiftEffect.h
    src/dsp/effects/HybridTransposeEffect.h
    src/dsp/effects/StftTransposeEffect.h
    src/dsp/effects/TransposeEffect.h
    src/dsp/effects/DoublerEffect.h
    src/dsp/effects/SynthSawEffect.h
    src/dsp/effects/MixerEffect.h
    src/dsp/effects/CompositeEffectProcessor.h
    src/dsp/effects/CompositeEffectProcessor.cpp

    # Presets
    src/presets/PresetTypes.h
    src/presets/PresetTypes.cpp
    src/presets/PresetTypesJson.h
    src/presets/PresetInspect.h
    src/presets/PresetInspect.cpp
    src/presets/PresetStorage.h
    src/presets/PresetStorage.cpp
    src/presets/CompositePresetTypes.h
    src/presets/CompositePresetStorage.h
    src/presets/CompositePresetStorage.cpp

    # Resources
    src/resources/CustomEffectLibrary.h
    src/resources/CustomEffectLibrary.cpp
    src/resources/ResourceLibrary.h
    src/resources/ResourceLibrary.cpp
    src/resources/PluginBinaryInfo.h
    src/resources/PluginBinaryInfo.cpp
    src/resources/PluginPathUtils.h
    src/resources/PluginPathUtils.cpp

    # Storage
    src/storage/JsonStore.h
    src/storage/JsonStore.cpp
    src/storage/LocalResourceIndex.h
    src/storage/LocalResourceIndex.cpp
    src/storage/LocalResourceIndexEdits.cpp
    src/storage/LocalResourceIndexFacets.cpp
    src/storage/LocalResourceIndexPrune.cpp
    src/storage/LocalResourceIndexInternal.h
    src/storage/LocalResourceIndexQuery.cpp
    src/storage/LocalResourceIndexSearch.cpp
    src/storage/LocalResourceIndexText.h
    src/storage/LocalResourceIndexText.cpp
    src/storage/StorageMigration.h
    src/storage/StorageMigration.cpp

    # Models
    src/models/ModelHasher.h
    src/models/ModelHasher.cpp
    src/models/ContentHash.h
    src/models/ContentHash.cpp

    # Music theory for the Scale Guide (docs/plans/scale-guide.md)
    src/music/MusicTheory.h
    src/music/MusicTheory.cpp
    src/music/MusicCatalog.h
    src/music/MusicCatalog.cpp
    src/music/Fretboard.h
    src/music/Fretboard.cpp
    src/music/ChordShapes.cpp
    src/music/Arpeggios.h
    src/music/Arpeggios.cpp
    src/music/ArpeggioProgression.h
    src/music/ArpeggioProgression.cpp
    src/music/ListenAnalysis.h
    src/music/ListenAnalysis.cpp
    src/music/ScalePlayback.h
    src/music/ScalePlayback.cpp
    src/music/ScaleGuideView.h
    src/music/ScaleGuideRequest.cpp
    src/music/ScaleGuideView.cpp

    # Utilities
    src/dsp/BeatGridAnalyzer.h
    src/dsp/BeatGridAnalyzer.cpp
    src/dsp/StemSegmentRunner.h
    src/dsp/StemSegmentRunner.cpp
    src/dsp/StemSeparator.h
    src/dsp/StemSeparator.cpp
    src/i18n/Strings.h
    src/i18n/Strings.cpp
    src/i18n/Strings.generated.cpp
    src/net/Http.h
    src/net/Http.cpp
    src/net/Tone3000OAuth.h
    src/net/Tone3000OAuth.cpp
    src/util/Base64.h
    src/util/Base64.cpp
    src/util/FileIO.h
    src/util/FileIO.cpp
    src/util/InterruptibleIo.h
    src/util/InterruptibleIo.cpp
    src/util/LongPath.h
    src/util/FileSystem.h
    src/util/FileSystem.cpp
    src/util/JsonSkimmer.h
    src/util/PathSanitizer.h
    src/util/PathSanitizer.cpp
    src/util/PathEncoding.h
    src/util/SessionLog.h
    src/util/SessionLog.cpp
    src/util/Sha256.h
    src/util/Sha256.cpp
    src/util/SystemMemory.h
    src/util/SystemMemory.cpp
    src/util/Utf8.h
    src/util/Wav.h
    src/util/Wav.cpp
    src/util/Qoa.h
    src/util/Qoa.cpp
    src/util/AudioDecoder.h
    src/util/AudioDecoder.cpp
    src/util/SpscRingBuffer.h

    # Automation
    src/automation/AutomationTypes.h
    src/automation/NodeChangeQueue.h
    src/automation/ParamRegistry.h
    src/automation/ParamRegistry.cpp
    src/automation/AutomationSlotTable.h
    src/automation/AutomationSlotTable.cpp
    src/automation/AutomationSlotTableJson.cpp
    src/automation/AutomationKeyboard.cpp
)

if(GUITARFX_CORE_ENABLE_WASM_EFFECTS)
    list(APPEND GUITARFX_CORE_SOURCES
        src/dsp/effects/WasmEffect.h
        src/dsp/effects/WasmEffect.cpp
        src/dsp/effects/WasmDescriptor.h
        src/dsp/effects/WasmDescriptor.cpp
        src/dsp/effects/WasmPlatform.h
        src/dsp/effects/WasmPlatform.cpp
    )
endif()

# Platform HTTP transport (WinHTTP on Windows, NSURLSession on Apple, optional libcurl on Linux).
# Lives in SoundshedGuitarCore so both the engine (stem model download) and SoundshedUiClient share it.
option(GUITARFX_UICLIENT_CURL "Linux: give the native UIs' HTTP a libcurl transport" OFF)
get_property(_guitarfx_languages GLOBAL PROPERTY ENABLED_LANGUAGES)
if(WIN32)
    list(APPEND GUITARFX_CORE_SOURCES "${CMAKE_CURRENT_SOURCE_DIR}/src/net/HttpWin.cpp")
elseif(APPLE AND "OBJCXX" IN_LIST _guitarfx_languages)
    list(APPEND GUITARFX_CORE_SOURCES "${CMAKE_CURRENT_SOURCE_DIR}/src/net/HttpApple.mm")
    set_source_files_properties("${CMAKE_CURRENT_SOURCE_DIR}/src/net/HttpApple.mm" PROPERTIES COMPILE_OPTIONS "-fobjc-arc")
elseif(GUITARFX_UICLIENT_CURL AND CMAKE_SYSTEM_NAME STREQUAL "Linux")
    find_package(CURL 7.68 REQUIRED) # curl_multi_wakeup; Ubuntu 20.04, where releases are built, has 7.68
    list(APPEND GUITARFX_CORE_SOURCES "${CMAKE_CURRENT_SOURCE_DIR}/src/net/HttpCurl.cpp")
else()
    list(APPEND GUITARFX_CORE_SOURCES "${CMAKE_CURRENT_SOURCE_DIR}/src/net/HttpNone.cpp")
endif()

# ---------------------------------------------------------------------------
# Library target
# ---------------------------------------------------------------------------

# Read version from parent directory's VERSION file (shared with JUCE builds)
if(NOT DEFINED GUITARFX_APP_VERSION)
    set(_VERSION_FILE "${CMAKE_CURRENT_SOURCE_DIR}/../juce/VERSION")
    if(EXISTS "${_VERSION_FILE}")
        file(STRINGS "${_VERSION_FILE}" GUITARFX_APP_VERSION)
        string(STRIP "${GUITARFX_APP_VERSION}" GUITARFX_APP_VERSION)
    else()
        set(GUITARFX_APP_VERSION "1.0.0")
    endif()
    message(STATUS "Soundshed Guitar version: ${GUITARFX_APP_VERSION}")
endif()

add_library(SoundshedGuitarCore STATIC ${GUITARFX_CORE_SOURCES})
set_target_properties(SoundshedGuitarCore PROPERTIES
    POSITION_INDEPENDENT_CODE ON)
guitarfx_disable_linux_gnu_unique(SoundshedGuitarCore)

# SimdFFT currently uses SSE3 intrinsics in all build configurations.
# Enable SSE3 explicitly for x86_64 slices so Debug builds compile consistently
# without leaking x86-only flags into universal arm64 compilations on macOS.
if(APPLE)
    set(_guitarfx_core_sse_arches "${CMAKE_OSX_ARCHITECTURES}")
    if(NOT _guitarfx_core_sse_arches)
        set(_guitarfx_core_sse_arches "${CMAKE_SYSTEM_PROCESSOR}")
    endif()

    if(_guitarfx_core_sse_arches MATCHES "x86_64")
        target_compile_options(SoundshedGuitarCore PRIVATE
            $<$<COMPILE_LANG_AND_ID:CXX,GNU,Clang,AppleClang>:SHELL:-Xarch_x86_64 -msse3>)
    endif()
elseif(CMAKE_SYSTEM_PROCESSOR MATCHES "^(AMD64|x86_64)$")
    target_compile_options(SoundshedGuitarCore PRIVATE
        $<$<COMPILE_LANG_AND_ID:CXX,GNU,Clang,AppleClang>:-msse3>)
endif()

# Build UI bundle from core/ui with npm when available.
# Uses a stamp file so the TS build only reruns when sources change.
if(GUITARFX_CORE_BUILD_WEB_UI)
    find_program(NPM_EXECUTABLE npm)
endif()
if(GUITARFX_CORE_BUILD_WEB_UI AND NPM_EXECUTABLE)
    file(GLOB_RECURSE _UI_TS_SOURCES CONFIGURE_DEPENDS
        "${GUITARFX_CORE_ROOT}/ui/ts/*.ts"
        "${GUITARFX_CORE_ROOT}/ui/tsconfig.json"
        "${GUITARFX_CORE_ROOT}/ui/package.json"
        "${GUITARFX_CORE_ROOT}/ui/scripts/*.js"
        "${GUITARFX_CORE_ROOT}/ui/index.template.html"
        "${GUITARFX_CORE_ROOT}/ui/ui-components/**/*")
    set(_UI_STAMP "${CMAKE_CURRENT_BINARY_DIR}/ui_build.stamp")

    # On Windows, npm is typically a .cmd shim. When invoked from another batch
    # context (MSBuild CustomBuild), it must be called via `call` or the
    # remaining commands (stamp touch) will not execute.
    if(WIN32)
        set(_UI_BUILD_CMD cmd /c call "${NPM_EXECUTABLE}" run build)
    else()
        set(_UI_BUILD_CMD "${NPM_EXECUTABLE}" run build)
    endif()

    add_custom_command(
        OUTPUT "${_UI_STAMP}"
        COMMAND ${_UI_BUILD_CMD}
        COMMAND ${CMAKE_COMMAND} -E touch "${_UI_STAMP}"
        WORKING_DIRECTORY "${GUITARFX_CORE_ROOT}/ui"
        DEPENDS ${_UI_TS_SOURCES}
        COMMENT "Building core UI TypeScript bundle")
    add_custom_target(SoundshedGuitarCoreUiBuild DEPENDS "${_UI_STAMP}")
    # Do not tie SoundshedGuitarCore to SoundshedGuitarCoreUiBuild: no C++ source includes
    # web UI outputs, so letting UI staging/copy targets depend on it lets npm run build
    # execute in parallel with C++ compilation (and keeps core unit tests independent of tsc).
elseif(GUITARFX_CORE_BUILD_WEB_UI)
    message(WARNING "npm not found; core UI TypeScript build will be skipped.")
endif()

# Keys bundled into the build come from the environment (CI passes repository
# secrets), never from the source tree. Without one the matching feature says
# it is unavailable. A generated header, not a compile definition, so the key
# stays off compiler command lines.
if(NOT DEFINED GUITARFX_JAM_YOUTUBE_API_KEY)
    set(GUITARFX_JAM_YOUTUBE_API_KEY "$ENV{GUITARFX_JAM_YOUTUBE_API_KEY}")
endif()
string(STRIP "${GUITARFX_JAM_YOUTUBE_API_KEY}" GUITARFX_JAM_YOUTUBE_API_KEY)
if(GUITARFX_JAM_YOUTUBE_API_KEY MATCHES "[\"\\\\]")
    message(FATAL_ERROR "GUITARFX_JAM_YOUTUBE_API_KEY contains a quote or backslash")
endif()
if(GUITARFX_JAM_YOUTUBE_API_KEY STREQUAL "")
    message(STATUS "Jam YouTube API key: not set; Jam search will be unavailable")
else()
    message(STATUS "Jam YouTube API key: bundled")
endif()
if(NOT DEFINED GUITARFX_TONE3000_PUBLISHABLE_KEY)
    set(GUITARFX_TONE3000_PUBLISHABLE_KEY "$ENV{GUITARFX_TONE3000_PUBLISHABLE_KEY}")
endif()
string(STRIP "${GUITARFX_TONE3000_PUBLISHABLE_KEY}" GUITARFX_TONE3000_PUBLISHABLE_KEY)
if(GUITARFX_TONE3000_PUBLISHABLE_KEY MATCHES "[\"\\\\]")
    message(FATAL_ERROR "GUITARFX_TONE3000_PUBLISHABLE_KEY contains a quote or backslash")
endif()
if(GUITARFX_TONE3000_PUBLISHABLE_KEY STREQUAL "")
    message(STATUS "Tone3000 publishable key: not set; Tone3000 OAuth sign-in will use runtime setting if configured")
else()
    message(STATUS "Tone3000 publishable key: bundled")
endif()
configure_file("${GUITARFX_CORE_ROOT}/config/BundledApiKeys.h.in"
               "${CMAKE_CURRENT_BINARY_DIR}/generated/BundledApiKeys.h" @ONLY)

target_include_directories(SoundshedGuitarCore
    PUBLIC
        "${GUITARFX_CORE_ROOT}/src"
    PRIVATE
        "${GUITARFX_CORE_ROOT}/config"
        "${CMAKE_CURRENT_BINARY_DIR}/generated"
)

# Framework-agnostic core target includes only core headers
target_compile_definitions(SoundshedGuitarCore
    PUBLIC
        NOMINMAX
        GUITARFX_APP_VERSION="${GUITARFX_APP_VERSION}"
)

if(GUITARFX_CORE_ENABLE_WASM_EFFECTS)
    target_compile_definitions(SoundshedGuitarCore PUBLIC GUITARFX_ENABLE_WASM_EFFECTS=1)
    # WasmPlatform.cpp asks macOS whether this process may run generated code.
    if(APPLE)
        target_link_libraries(SoundshedGuitarCore PRIVATE "-framework Security" "-framework CoreFoundation")
    endif()
endif()

# Link dependencies
target_link_libraries(SoundshedGuitarCore
    PUBLIC
        nlohmann_json::nlohmann_json
    PRIVATE
        guitarfx_miniz
        guitarfx_minimp3
        guitarfx_sqlite
)

if(TARGET guitarfx_wasmtime)
    target_link_libraries(SoundshedGuitarCore PUBLIC guitarfx_wasmtime)
endif()

# NeuralAmpModelerCore — consumer must provide this target or set include dirs
if(TARGET NeuralAmpModelerCore)
    target_link_libraries(SoundshedGuitarCore PUBLIC NeuralAmpModelerCore)
elseif(TARGET nam)
    target_link_libraries(SoundshedGuitarCore PUBLIC nam)
endif()

if(DEFINED NeuralAmpModelerCore_SOURCE_DIR)
    target_include_directories(SoundshedGuitarCore SYSTEM PUBLIC
        "${NeuralAmpModelerCore_SOURCE_DIR}"
        "${NeuralAmpModelerCore_SOURCE_DIR}/Dependencies/eigen"
    )
    if(NOT TARGET nlohmann_json::nlohmann_json)
        target_include_directories(SoundshedGuitarCore SYSTEM PUBLIC
            "${NeuralAmpModelerCore_SOURCE_DIR}/Dependencies/nlohmann"
        )
    endif()
endif()

# The fused WaveNet pass the model cache builds NAM models on; its own scope, so it is optimised
# in Debug as the NAM core is.
add_subdirectory("${CMAKE_CURRENT_SOURCE_DIR}/cmake/FusedWaveNet"
                 "${CMAKE_CURRENT_BINARY_DIR}/FusedWaveNet")
target_link_libraries(SoundshedGuitarCore PUBLIC SoundshedGuitarFusedWaveNet)

# The polyphonic note detector behind Guitar to MIDI's Polyphonic mode; its own scope for the same
# reason.
add_subdirectory("${CMAKE_CURRENT_SOURCE_DIR}/cmake/PolyNotes"
                 "${CMAKE_CURRENT_BINARY_DIR}/PolyNotes")
target_link_libraries(SoundshedGuitarCore PUBLIC SoundshedGuitarPolyNotes)

# Local HTDemucs 6-stem separator for the Practice Tool (experimental).
if(GUITARFX_CORE_ENABLE_STEM_SEPARATION AND DEFINED demucs_cpp_SOURCE_DIR AND EXISTS "${demucs_cpp_SOURCE_DIR}/src/model.hpp")
    add_subdirectory("${CMAKE_CURRENT_SOURCE_DIR}/cmake/Demucs"
                     "${CMAKE_CURRENT_BINARY_DIR}/Demucs")
    target_link_libraries(SoundshedGuitarCore PUBLIC SoundshedGuitarDemucs)
    target_compile_definitions(SoundshedGuitarCore PUBLIC GUITARFX_ENABLE_STEM_SEPARATION=1)
endif()

if(WIN32)
    target_link_libraries(SoundshedGuitarCore PRIVATE winhttp bcrypt)
elseif(APPLE AND "OBJCXX" IN_LIST _guitarfx_languages)
    target_link_libraries(SoundshedGuitarCore PRIVATE "-framework Foundation")
elseif(GUITARFX_UICLIENT_CURL AND CMAKE_SYSTEM_NAME STREQUAL "Linux")
    target_link_libraries(SoundshedGuitarCore PRIVATE CURL::libcurl)
endif()

if(DEFINED nam_oversampler_audio_dsp_tools_SOURCE_DIR)
    # A generated copy of its resampler with local fixes, not the checkout itself; see the module.
    include("${CMAKE_CURRENT_LIST_DIR}/cmake/GuitarfxAudioDSPTools.cmake")
    guitarfx_prepare_audio_dsp_tools("${nam_oversampler_audio_dsp_tools_SOURCE_DIR}"
                                     _guitarfx_audio_dsp_tools_include)
    target_include_directories(SoundshedGuitarCore SYSTEM PUBLIC "${_guitarfx_audio_dsp_tools_include}")
endif()

# Signalsmith headers
if(TARGET signalsmith_linear::headers)
    target_link_libraries(SoundshedGuitarCore PUBLIC signalsmith_linear::headers)
elseif(DEFINED signalsmith_linear_SOURCE_DIR)
    target_include_directories(SoundshedGuitarCore SYSTEM PUBLIC "${signalsmith_linear_SOURCE_DIR}/include")
endif()

if(TARGET signalsmith_stretch::headers)
    target_link_libraries(SoundshedGuitarCore PUBLIC signalsmith_stretch::headers)
elseif(DEFINED signalsmith_stretch_SOURCE_DIR)
    target_include_directories(SoundshedGuitarCore SYSTEM PUBLIC "${signalsmith_stretch_SOURCE_DIR}")
endif()

if(DEFINED stftpitchshift_SOURCE_DIR AND EXISTS "${stftpitchshift_SOURCE_DIR}/cpp/StftPitchShift/STFT.h")
    target_include_directories(SoundshedGuitarCore SYSTEM PUBLIC "${stftpitchshift_SOURCE_DIR}/cpp")
else()
    message(FATAL_ERROR "stftPitchShift sources are required for transpose_stft. Set stftpitchshift_SOURCE_DIR or enable GUITARFX_CORE_FETCH_DEPS.")
endif()

# Platform flags
if(WIN32)
    target_compile_definitions(SoundshedGuitarCore PUBLIC _WIN32 WIN32 _WINDOWS)
    target_compile_options(SoundshedGuitarCore PRIVATE $<$<CXX_COMPILER_ID:MSVC>:/bigobj>)
endif()

# Release optimization flags — architecture-aware and safe for universal macOS builds
guitarfx_apply_release_optimizations(SoundshedGuitarCore)

set_target_properties(SoundshedGuitarCore PROPERTIES
    CXX_STANDARD 20
    CXX_STANDARD_REQUIRED ON
    FOLDER "GuitarFX"
)

# Precompiled header — speeds up parsing of heavy template libraries
target_precompile_headers(SoundshedGuitarCore PRIVATE
    <string>
    <vector>
    <memory>
    <algorithm>
    <unordered_map>
    <functional>
    <cmath>
    <nlohmann/json.hpp>
)

# ---------------------------------------------------------------------------
# UI client library
# ---------------------------------------------------------------------------
# What Soundshed Nano Q's native UI knows about the engine: the message protocol from
# the UI's side, the state it mirrors, and the presentation logic that is not drawing
# (docs/plans/native-ui.md). JUCE-free, so ctest covers it against a real headless
# PluginController; the views that use it live in nanoq/src/ui. A library of its own
# so the engine does not carry it.
file(GLOB GUITARFX_UICLIENT_SOURCES CONFIGURE_DEPENDS
    "${CMAKE_CURRENT_SOURCE_DIR}/src/uiclient/*.cpp"
    "${CMAKE_CURRENT_SOURCE_DIR}/src/uiclient/*.h")

add_library(SoundshedUiClient STATIC ${GUITARFX_UICLIENT_SOURCES})
target_link_libraries(SoundshedUiClient PUBLIC SoundshedGuitarCore)
target_include_directories(SoundshedUiClient PUBLIC "${CMAKE_CURRENT_SOURCE_DIR}/src")
target_compile_options(SoundshedUiClient PRIVATE $<TARGET_PROPERTY:SoundshedGuitarCore,COMPILE_OPTIONS>)
guitarfx_apply_release_optimizations(SoundshedUiClient)
# PIC, as SoundshedGuitarCore: the JUCE VST3/CLAP shared objects link it on Linux.
set_target_properties(SoundshedUiClient PROPERTIES
    CXX_STANDARD 20
    CXX_STANDARD_REQUIRED ON
    POSITION_INDEPENDENT_CODE ON
    FOLDER "GuitarFX"
)

# Precompiled header — speeds up parsing of nlohmann/json and STL across the 50+ UI client TUs
target_precompile_headers(SoundshedUiClient PRIVATE
    <string>
    <vector>
    <memory>
    <algorithm>
    <unordered_map>
    <functional>
    <cmath>
    <nlohmann/json.hpp>
)
if(APPLE AND "OBJCXX" IN_LIST _guitarfx_languages)
    set_source_files_properties("${CMAKE_CURRENT_SOURCE_DIR}/src/net/HttpApple.mm"
        PROPERTIES SKIP_PRECOMPILE_HEADERS ON)
endif()

# ---------------------------------------------------------------------------
# Tests (optional)
# ---------------------------------------------------------------------------
if(GUITARFX_CORE_BUILD_TESTS)
    enable_testing()
    add_subdirectory(tests)
endif()

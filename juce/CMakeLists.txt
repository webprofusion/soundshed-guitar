cmake_minimum_required(VERSION 3.25)

# This tells cmake we have goodies in the /cmake folder
list(APPEND CMAKE_MODULE_PATH "${CMAKE_CURRENT_SOURCE_DIR}/cmake")
include (PamplejuceVersion)

# Change me!
# This is the internal name of the project and the name of JUCE's shared code target
# Note: This cannot have spaces (it may be 2024, but you can't have it all!)
# Worry not, JUCE's PRODUCT_NAME can have spaces (and is what DAWs display)
set(PROJECT_NAME "SoundshedGuitar")

# Worry not, JUCE's PRODUCT_NAME can have spaces (and is what DAWs will display)
# You can also just have it be the same thing as PROJECT_NAME
# You may want to append the major version on the end of this (and PROJECT_NAME) ala:
#   set(PROJECT_NAME "MyPlugin_v${MAJOR_VERSION}")
# Doing so enables major versions to show up in IDEs and DAWs as separate plugins
# allowing you to change parameters and behavior without breaking existing user projects
set(PRODUCT_NAME "Soundshed Guitar")

# Change me! Used for the MacOS bundle name and Installers
set(COMPANY_NAME "Soundshed")

# Change me! Used for the MacOS bundle identifier (and signing)
set(BUNDLE_ID "com.soundshed.guitar")

# A phone or tablet: Android (android/, docs/android-build.md) or iOS and iPadOS
# (ios/, docs/ios-build.md). The app owns the screen, there is one instance and no
# window manager, and there are no desktop plugin formats. Known before project()
# because CMAKE_SYSTEM_NAME comes from the command line (or Gradle's toolchain).
if(CMAKE_SYSTEM_NAME STREQUAL "Android" OR CMAKE_SYSTEM_NAME STREQUAL "iOS")
    set(SSG_MOBILE ON)
    set(SSG_MOBILE_DEFINE 1)
else()
    set(SSG_MOBILE OFF)
    set(SSG_MOBILE_DEFINE 0)
endif()

# Change me! Set the plugin formats you want built
# Valid choices: AAX Unity VST VST3 AU AUv3 Standalone LV2
#
# Android has no plugin host to load AU/VST3/AAX into, and JUCE emits every
# format as its own shared library, so the standalone app is the only format
# worth building there. iOS could take an AUv3 as well, but the standalone app is
# the port; an AUv3 is a separate piece of work (docs/ios-build.md).
#
# AAX is off by default in every build and installer. Turn it back on with
# -DGUITARFX_ENABLE_AAX=ON (build_macos.sh and build_windows.bat pass this when
# GUITARFX_ENABLE_AAX=1 is set in the environment).
option(GUITARFX_ENABLE_AAX "Build the AAX (Pro Tools) plugin target" OFF)

if(SSG_MOBILE)
    set(FORMATS Standalone)
else()
    set(FORMATS Standalone AU VST3)
    if(GUITARFX_ENABLE_AAX)
        list(APPEND FORMATS AAX)
    endif()
endif()
option(GUITARFX_ENABLE_LV2 "Build the LV2 plugin target on Linux" OFF)

if(LINUX AND GUITARFX_ENABLE_LV2)
    list(APPEND FORMATS LV2)
endif()

set(GUITARFX_LV2_URI "urn:soundshed:guitar" CACHE STRING "Stable LV2 URI for Soundshed Guitar")

# Hosting third-party plugins needs a desktop plugin format on disk. Android has
# none, so the format manager is compiled with no formats registered and the
# "add a plugin" paths simply find nothing. iOS has AUv3 hosting, which this app
# has never been built or tested against, so it is off there too.
if(SSG_MOBILE)
    set(GUITARFX_PLUGINHOST_ENABLED 0)
else()
    set(GUITARFX_PLUGINHOST_ENABLED 1)
endif()

set(GUITARFX_VST3_AUTO_MANIFEST TRUE)

if(WIN32
    AND CMAKE_GENERATOR_PLATFORM MATCHES "^ARM64(EC)?$"
   AND NOT CMAKE_HOST_SYSTEM_PROCESSOR STREQUAL "ARM64"
   AND NOT CMAKE_HOST_SYSTEM_PROCESSOR STREQUAL "aarch64")
    set(GUITARFX_VST3_AUTO_MANIFEST FALSE)
endif()

# Oldest macOS the build runs on. 11.0 is the floor anyway for Apple Silicon, and
# the UI's color-mix() (used throughout, with no fallback) needs the WebKit from
# Safari 16.2, which Big Sur gets and Catalina (10.15, the old target) doesn't.
# Must be set before project(); a value set on the command line or in the
# environment still wins. Keep juce/packaging/distribution.xml.template in step.
#
# On iOS the same variable is the minimum iOS version for the whole tree: 15.0, the
# oldest iOS that runs on every device iOS 13 does (iPhone 6s/SE, iPad Air 2, iPad mini 4).
# Soundshed Guitar's app target raises its own minimum to the WebKit floor below, where the
# target exists.
if(CMAKE_SYSTEM_NAME STREQUAL "iOS")
    if(NOT CMAKE_OSX_DEPLOYMENT_TARGET AND NOT DEFINED ENV{IPHONEOS_DEPLOYMENT_TARGET})
        set(CMAKE_OSX_DEPLOYMENT_TARGET "15.0" CACHE STRING "Minimum iOS version" FORCE)
    endif()
elseif(NOT CMAKE_OSX_DEPLOYMENT_TARGET AND NOT DEFINED ENV{MACOSX_DEPLOYMENT_TARGET})
    set(CMAKE_OSX_DEPLOYMENT_TARGET "11.0" CACHE STRING "Minimum macOS version" FORCE)
endif()

# For simplicity, the name of the CMake project is also the name of the target
project(${PROJECT_NAME} VERSION ${CURRENT_VERSION})

# Enable Objective-C / Objective-C++ on Apple before adding core/ so SoundshedGuitarCore
# builds its native NSURLSession HTTP transport (HttpApple.mm) instead of falling back to HttpNone.cpp.
if(APPLE)
    enable_language(OBJC OBJCXX)
endif()

# Static libraries do not link against each other; allow MSBuild and Ninja to compile
# SoundshedGuitarCore, SoundshedUiClient, SoundshedNanoQUi, and SharedCode concurrently
# instead of waiting serially for each upstream .lib to archive.
set(CMAKE_OPTIMIZE_DEPENDENCIES ON)

if(MSVC)
    # Parallel compilation across every target in the JUCE tree (SoundshedNanoQUi,
    # Elements, Artist, libwebp, clap-juce-extensions, and format wrappers), not just core.
    add_compile_options(
        "$<$<COMPILE_LANG_AND_ID:C,MSVC>:/MP>"
        "$<$<COMPILE_LANG_AND_ID:CXX,MSVC>:/MP>")

    # Embed debug info (/Z7, sccache-compatible) only in Debug and RelWithDebInfo.
    # Release builds do not emit PDBs; setting Embedded unconditionally bloated the
    # Release static libraries to >2 GB of CodeView records that link.exe discarded.
    cmake_policy(SET CMP0141 NEW)
    set(CMAKE_POLICY_DEFAULT_CMP0141 NEW CACHE STRING "" FORCE)
    set(CMAKE_MSVC_DEBUG_INFORMATION_FORMAT "$<$<CONFIG:Debug,RelWithDebInfo>:Embedded>" CACHE STRING "" FORCE)
endif()

# Modern concise way to add dependencies to your project
include (CPM)
include(FetchContent)

# Declares GUITARFX_CORE_SIMD_LEVEL (avx2/avx/sse2), the deprecated
# GUITARFX_CORE_ENABLE_AVX2 shim, and guitarfx_apply_simd_arch_flags(). Included
# after project() because it probes the compiler for /arch: support.
include("${CMAKE_CURRENT_LIST_DIR}/../core/cmake/GuitarfxSimdLevel.cmake")

CPMAddPackage(
    NAME nlohmann_json
    GITHUB_REPOSITORY nlohmann/json
    VERSION 3.12.0
)

if (WIN32)
    include("${CMAKE_CURRENT_LIST_DIR}/../core/cmake/GuitarfxIPPConfig.cmake")
    include("${CMAKE_CURRENT_LIST_DIR}/../core/cmake/GuitarfxWindowsArch.cmake")
    guitarfx_detect_windows_arch(_guitarfx_windows_target_arch)

    if(_guitarfx_windows_target_arch MATCHES "^(x64|amd64|x86_64)$")
        CPMAddPackage(
            NAME intelipp_static_win_x64
            URL https://www.nuget.org/api/v2/package/intelipp.static.win-x64/${GUITARFX_IPP_WIN_X64_VERSION}
        )
    elseif(_guitarfx_windows_target_arch MATCHES "^(win32|x86|i386)$")
        CPMAddPackage(
            NAME intelipp_static_win_x86
            URL https://www.nuget.org/api/v2/package/intelipp.static.win-x86/${GUITARFX_IPP_WIN_X86_VERSION}
        )
    endif()
endif()

include(PamplejuceIPP)
if(GUITARFX_IPP_AVAILABLE)
    set(SIGNALSMITH_USE_IPP ON CACHE BOOL "Use Intel IPP backend for Signalsmith Linear" FORCE)
endif()

# Signalsmith headers are provided transitively by SoundshedGuitarCore.

# Windows x86 keeps WASM effects: Wasmtime publishes an i686-windows C API bundle.

# Configures universal binaries and decides which version of macOS to support
include(PamplejuceMacOS)

# Wasmtime publishes no iOS C API bundle (and iOS forbids the JIT it would need),
# so, as on Android, the generic WASM effect host is unavailable. The SIMD level
# matters only for the x86_64 simulator on an Intel Mac, where the host's CPU is not
# known when the project is generated.
if(IOS)
    set(GUITARFX_CORE_ENABLE_WASM_EFFECTS OFF CACHE BOOL "Build the generic WASM effect host" FORCE)
    set(GUITARFX_CORE_SIMD_LEVEL "sse2" CACHE STRING "" FORCE)
    message(STATUS "iOS build detected; disabling WASM effects (no Wasmtime C API bundle for iOS).")
endif()

# A universal macOS build keeps WASM effects: the core joins Wasmtime's arm64 and x86_64
# libraries into one (core/CMakeLists.txt, guitarfx_fetch_wasmtime_bundle).

# Plain char is unsigned on Linux arm64, and WDL (in the resampler) refuses to
# compile unless it is signed, because its code assumes it. As in the Android
# build: force signed char for the whole tree, which keeps char the same as on
# x86, Windows and Apple, and is a no-op on x86_64 Linux.
if(CMAKE_SYSTEM_NAME STREQUAL "Linux")
    add_compile_options($<$<COMPILE_LANG_AND_ID:CXX,GNU,Clang>:-fsigned-char>
                        $<$<COMPILE_LANG_AND_ID:C,GNU,Clang>:-fsigned-char>)
endif()

# iOS below 13 (ios/build.sh legacy): std::filesystem built into the app. A no-op otherwise.
# Before the core, so that it reaches every target.
include("${CMAKE_CURRENT_LIST_DIR}/../ios/cmake/IosFilesystemBackDeploy.cmake")

# Shared core library (framework-agnostic DSP, presets, resources, controller)
set(GUITARFX_CORE_FETCH_DEPS ON CACHE BOOL "" FORCE)
if(CMAKE_SYSTEM_NAME STREQUAL "Linux")
    # JUCE's own Linux client speaks only plain http with JUCE_USE_CURL=0, so the engine and the
    # native UIs use the core's libcurl transport there.
    set(GUITARFX_UICLIENT_CURL ON CACHE BOOL "" FORCE)
endif()
add_subdirectory(${CMAKE_CURRENT_SOURCE_DIR}/../core
                 ${CMAKE_BINARY_DIR}/core)

# Couple tweaks that IMO should be JUCE defaults
include(JUCEDefaults)

option(GUITARFX_WKWEBVIEW_INLINE_MEDIA_PLAYBACK "Enable inline media playback on Apple WKWebView where supported" ON)
option(GUITARFX_WKWEBVIEW_DISABLE_MEDIA_USER_ACTION "Disable Apple WKWebView user-action requirement for media playback where supported" ON)

set(_guitarfx_enable_jam_default ON)
option(GUITARFX_ENABLE_JAM "Enable the Jam panel in the packaged UI" ${_guitarfx_enable_jam_default})

set(_GUITARFX_GENERATED_UI_DIR "${CMAKE_CURRENT_BINARY_DIR}/generated/ui")
file(MAKE_DIRECTORY "${_GUITARFX_GENERATED_UI_DIR}")
if(GUITARFX_ENABLE_JAM)
    set(GUITARFX_ENABLE_JAM_JS "true")
else()
    set(GUITARFX_ENABLE_JAM_JS "false")
endif()
configure_file(
    "${CMAKE_CURRENT_SOURCE_DIR}/cmake/ui-build-flags.js.in"
    "${_GUITARFX_GENERATED_UI_DIR}/build-flags.js"
    @ONLY)

# WebView2 static SDK package location (NuGet packages root)
if(WIN32)
    set(GUITARFX_WEBVIEW2_VERSION "1.0.3856.49" CACHE STRING "WebView2 NuGet package version")
    option(GUITARFX_AUTO_INSTALL_WEBVIEW2 "Auto-download WebView2 NuGet package when missing" ON)
    # The loader is linked statically on every architecture, so no WebView2Loader.dll has to sit
    # beside a plugin, where a host's DLL search would not find it. cmake/FindWebView2.cmake picks
    # the library (ARM64EC takes the x64 one).
    set(GUITARFX_WINDOWS_PACKAGE_ARCH "x86_64-win")

    if(_guitarfx_windows_target_arch MATCHES "^(arm64ec)$")
        set(GUITARFX_WINDOWS_PACKAGE_ARCH "arm64ec-win")
    elseif(_guitarfx_windows_target_arch MATCHES "^(arm64|aarch64)$")
        set(GUITARFX_WINDOWS_PACKAGE_ARCH "arm64-win")
    elseif(_guitarfx_windows_target_arch MATCHES "^(win32|x86|i386)$")
        set(GUITARFX_WINDOWS_PACKAGE_ARCH "x86-win")
    endif()

    set(_nuget_packages_root "")

    if(DEFINED ENV{JUCE_WEBVIEW2_PACKAGE_LOCATION} AND NOT "$ENV{JUCE_WEBVIEW2_PACKAGE_LOCATION}" STREQUAL "")
        file(TO_CMAKE_PATH "$ENV{JUCE_WEBVIEW2_PACKAGE_LOCATION}" _nuget_packages_root)
    elseif(DEFINED ENV{USERPROFILE} AND EXISTS "$ENV{USERPROFILE}/AppData/Local/PackageManagement/NuGet/Packages")
        file(TO_CMAKE_PATH "$ENV{USERPROFILE}/AppData/Local/PackageManagement/NuGet/Packages" _nuget_packages_root)
    elseif(DEFINED ENV{NUGET_PACKAGES} AND NOT "$ENV{NUGET_PACKAGES}" STREQUAL "")
        file(TO_CMAKE_PATH "$ENV{NUGET_PACKAGES}" _nuget_packages_root)
    elseif(DEFINED ENV{USERPROFILE} AND EXISTS "$ENV{USERPROFILE}/.nuget/packages")
        file(TO_CMAKE_PATH "$ENV{USERPROFILE}/.nuget/packages" _nuget_packages_root)
    endif()

    if((NOT DEFINED JUCE_WEBVIEW2_PACKAGE_LOCATION OR JUCE_WEBVIEW2_PACKAGE_LOCATION STREQUAL "") AND NOT _nuget_packages_root STREQUAL "")
        set(JUCE_WEBVIEW2_PACKAGE_LOCATION "${_nuget_packages_root}" CACHE PATH "WebView2 NuGet packages root")
    endif()

    if((NOT DEFINED WebView2_root_dir OR WebView2_root_dir STREQUAL "") AND NOT JUCE_WEBVIEW2_PACKAGE_LOCATION STREQUAL "")
        set(WebView2_root_dir "${JUCE_WEBVIEW2_PACKAGE_LOCATION}/microsoft.web.webview2/${GUITARFX_WEBVIEW2_VERSION}" CACHE PATH "WebView2 package directory")
    endif()

    set(_webview2_header_hint "${WebView2_root_dir}/build/native/include/WebView2.h")
    if((NOT DEFINED WebView2_root_dir OR WebView2_root_dir STREQUAL "" OR NOT EXISTS "${_webview2_header_hint}") AND GUITARFX_AUTO_INSTALL_WEBVIEW2)
        set(_webview2_download_root "${CMAKE_BINARY_DIR}/_deps/microsoft.web.webview2/${GUITARFX_WEBVIEW2_VERSION}")
        set(_webview2_header_downloaded "${_webview2_download_root}/build/native/include/WebView2.h")

        if(NOT EXISTS "${_webview2_header_downloaded}")
            file(MAKE_DIRECTORY "${_webview2_download_root}")
            set(_webview2_nupkg "${CMAKE_BINARY_DIR}/_deps/microsoft.web.webview2.${GUITARFX_WEBVIEW2_VERSION}.nupkg")
            file(DOWNLOAD
                "https://www.nuget.org/api/v2/package/Microsoft.Web.WebView2/${GUITARFX_WEBVIEW2_VERSION}"
                "${_webview2_nupkg}"
                STATUS _webview2_download_status
                SHOW_PROGRESS
                TLS_VERIFY ON)

            list(GET _webview2_download_status 0 _webview2_download_code)
            if(_webview2_download_code EQUAL 0)
                file(ARCHIVE_EXTRACT INPUT "${_webview2_nupkg}" DESTINATION "${_webview2_download_root}")
            else()
                list(GET _webview2_download_status 1 _webview2_download_message)
                message(WARNING "WebView2 NuGet auto-download failed: ${_webview2_download_message}")
            endif()
        endif()

        if(EXISTS "${_webview2_header_downloaded}")
            set(WebView2_root_dir "${_webview2_download_root}" CACHE PATH "WebView2 package directory" FORCE)
            message(STATUS "Using auto-downloaded WebView2 package at ${WebView2_root_dir}")
        endif()
    endif()

    set(GUITARFX_ASIO_SDK_DIR "" CACHE PATH "Optional path to a custom Steinberg ASIO SDK root folder")
    set(GUITARFX_JUCE_ASIO_ENABLED 1)
    set(GUITARFX_JUCE_ASIO_USE_EXTERNAL_SDK 0)
    set(_guitarfx_asio_external_include_dirs "")

    if(GUITARFX_ASIO_SDK_DIR STREQUAL "" AND DEFINED ENV{ASIO_SDK_DIR} AND NOT "$ENV{ASIO_SDK_DIR}" STREQUAL "")
        file(TO_CMAKE_PATH "$ENV{ASIO_SDK_DIR}" _asio_sdk_dir_from_env)
        set(GUITARFX_ASIO_SDK_DIR "${_asio_sdk_dir_from_env}" CACHE PATH "Optional path to a custom Steinberg ASIO SDK root folder" FORCE)
    endif()

    if(NOT GUITARFX_ASIO_SDK_DIR STREQUAL "")
        set(_guitarfx_asio_header_candidates
            "${GUITARFX_ASIO_SDK_DIR}/iasiodrv.h"
            "${GUITARFX_ASIO_SDK_DIR}/host/iasiodrv.h"
            "${GUITARFX_ASIO_SDK_DIR}/common/iasiodrv.h")

        foreach(_guitarfx_asio_header IN LISTS _guitarfx_asio_header_candidates)
            if(EXISTS "${_guitarfx_asio_header}")
                set(GUITARFX_JUCE_ASIO_USE_EXTERNAL_SDK 1)
                break()
            endif()
        endforeach()

        if(GUITARFX_JUCE_ASIO_USE_EXTERNAL_SDK)
            list(APPEND _guitarfx_asio_external_include_dirs
                "${GUITARFX_ASIO_SDK_DIR}"
                "${GUITARFX_ASIO_SDK_DIR}/host"
                "${GUITARFX_ASIO_SDK_DIR}/common")
            list(REMOVE_DUPLICATES _guitarfx_asio_external_include_dirs)
            message(STATUS "Windows ASIO enabled using external SDK at ${GUITARFX_ASIO_SDK_DIR}")
        else()
            message(WARNING "GUITARFX_ASIO_SDK_DIR='${GUITARFX_ASIO_SDK_DIR}' does not contain iasiodrv.h; falling back to JUCE bundled ASIO sources.")
        endif()
    else()
        message(STATUS "Windows ASIO enabled using JUCE bundled ASIO sources")
    endif()
else()
    set(GUITARFX_JUCE_ASIO_ENABLED 0)
    set(GUITARFX_JUCE_ASIO_USE_EXTERNAL_SDK 0)
    set(_guitarfx_asio_external_include_dirs "")
endif()

# Keep sccache-compatible /Z7 in Debug and RelWithDebInfo only (no debug bloat in Release).
set(CMAKE_POLICY_DEFAULT_CMP0141        NEW                                            CACHE STRING "" FORCE)
set(CMAKE_MSVC_DEBUG_INFORMATION_FORMAT "$<$<CONFIG:Debug,RelWithDebInfo>:Embedded>" CACHE STRING "" FORCE)

# JUCE is setup in the /JUCE folder and this build enforces a pinned JUCE version.
# If your checkout drifts, configure will fail with an actionable message.
set(GUITARFX_REQUIRED_JUCE_VERSION "9.0.6")
set(_guitarfx_juce_core_header "${CMAKE_CURRENT_SOURCE_DIR}/JUCE/modules/juce_core/juce_core.h")
if(NOT EXISTS "${_guitarfx_juce_core_header}")
    message(FATAL_ERROR "Missing JUCE checkout at ${_guitarfx_juce_core_header}. Ensure JUCE is available in juce/JUCE.")
endif()
file(READ "${_guitarfx_juce_core_header}" _guitarfx_juce_core_contents)
string(REGEX MATCH "version:[ \t]*([0-9]+\\.[0-9]+\\.[0-9]+)" _guitarfx_juce_version_match "${_guitarfx_juce_core_contents}")
if(NOT _guitarfx_juce_version_match)
    message(FATAL_ERROR "Unable to detect JUCE version from ${_guitarfx_juce_core_header}")
endif()
set(_guitarfx_detected_juce_version "${CMAKE_MATCH_1}")
if(NOT _guitarfx_detected_juce_version STREQUAL GUITARFX_REQUIRED_JUCE_VERSION)
    message(FATAL_ERROR
        "JUCE version mismatch: required ${GUITARFX_REQUIRED_JUCE_VERSION}, found ${_guitarfx_detected_juce_version}. "
        "Please checkout tag ${GUITARFX_REQUIRED_JUCE_VERSION} in juce/JUCE.")
endif()
message(STATUS "Using pinned JUCE version ${_guitarfx_detected_juce_version}")

# On Github Actions, JUCE checkout provisioning is handled by the workflow checkout step.
add_subdirectory(JUCE)

# Optional legacy (.dll / .vst / .so) plugin hosting via FST (GPLv3+ header).
include(LegacyPluginHost)

# JUCE's recommended LTO flags (/GL + /LTCG on MSVC, -flto on Clang/GCC).
# On MSVC, only JUCE's SharedCode wrapper links this (SoundshedGuitarCore, NAM,
# FusedWaveNet, and PolyNotes do not compile with /GL), so /GL adds no DSP
# optimization while forcing link.exe to run full LTCG over JUCE once per format
# (~60 s each) and hitting ICE C1001 on MSVC ARM64. Keep it opt-in on MSVC.
option(GUITARFX_ENABLE_MSVC_LTO "Enable MSVC /GL + /LTCG on JUCE wrapper code" OFF)
# Opt-in on GCC too, for the same lack of DSP gain: with the Nano Q UI in the link, GCC 13's LTO
# stage crashed linking the Linux Standalone (internal compiler error in
# add_symbol_to_partition_1, x64 and arm64), even with Elements and Artist built without LTO.
option(GUITARFX_ENABLE_GCC_LTO "Enable GCC -flto on JUCE wrapper code" OFF)
add_library(guitarfx_lto_flags INTERFACE)
if(MSVC)
    set(_guitarfx_lto_wanted ${GUITARFX_ENABLE_MSVC_LTO})
    if(_guitarfx_windows_target_arch MATCHES "^(arm64|arm64ec|aarch64)$")
        set(_guitarfx_lto_wanted OFF)
    endif()
elseif(CMAKE_CXX_COMPILER_ID STREQUAL "GNU")
    set(_guitarfx_lto_wanted ${GUITARFX_ENABLE_GCC_LTO})
else()
    set(_guitarfx_lto_wanted ON)
endif()
if(_guitarfx_lto_wanted)
    target_link_libraries(guitarfx_lto_flags INTERFACE juce::juce_recommended_lto_flags)
endif()

# Add CLAP format
if(POLICY CMP0177)
    cmake_policy(SET CMP0177 NEW)
endif()
add_subdirectory(modules/clap-juce-extensions EXCLUDE_FROM_ALL)

# Add any other modules you want modules here, before the juce_add_plugin call
# juce_add_module(modules/my_module)

# iOS and iPadOS app options (ignored on every other platform). Any way up, as on Android,
# but for an iPhone upside down, which iOS advises against. Full screen, so iPad Split View
# cannot squeeze it. No status bar: on an
# iPad it would take the header's top strip for a clock. Background audio keeps the
# amp running while another app plays a backing track.
set(GUITARFX_IOS_APP_OPTIONS
    TARGETED_DEVICE_FAMILY "1,2"
    IPHONE_SCREEN_ORIENTATIONS
        UIInterfaceOrientationPortrait
        UIInterfaceOrientationLandscapeLeft
        UIInterfaceOrientationLandscapeRight
    IPAD_SCREEN_ORIENTATIONS
        UIInterfaceOrientationPortrait
        UIInterfaceOrientationPortraitUpsideDown
        UIInterfaceOrientationLandscapeLeft
        UIInterfaceOrientationLandscapeRight
    REQUIRES_FULL_SCREEN TRUE
    STATUS_BAR_HIDDEN TRUE
    BACKGROUND_AUDIO_ENABLED TRUE)

# See `docs/CMake API.md` in the JUCE repo for all config options
juce_add_plugin("${PROJECT_NAME}"
    # Icons for the standalone app
    ICON_BIG "${CMAKE_CURRENT_SOURCE_DIR}/../core/ui/images/icon.png"
    ICON_SMALL "${CMAKE_CURRENT_SOURCE_DIR}/../core/ui/images/icon_sm.png"

    # Change me!
    COMPANY_NAME "${COMPANY_NAME}"
    BUNDLE_ID "${BUNDLE_ID}"

    # Keep build artefacts local; installers handle deployment to system plugin folders.
    COPY_PLUGIN_AFTER_BUILD FALSE

    # Change me!
    # A four-character plugin id
    # First character MUST be uppercase for AU formats
    PLUGIN_MANUFACTURER_CODE Shed

    # Change me!
    # A unique four-character plugin id
    # Note: this must have at least one upper-case character
    PLUGIN_CODE SND1
    LV2URI "${GUITARFX_LV2_URI}"
    FORMATS "${FORMATS}"
    VST3_AUTO_MANIFEST ${GUITARFX_VST3_AUTO_MANIFEST}
    NEEDS_WEB_BROWSER TRUE
    NEEDS_WEBVIEW2 TRUE
    NEEDS_MIDI_INPUT TRUE
    # The only MIDI sent is the preset name for the controller's display (ControllerDisplayFeed).
    NEEDS_MIDI_OUTPUT TRUE
    # The AU stays an audio effect ('aufx'), as 1.5.0 shipped it. Left unset, NEEDS_MIDI_INPUT
    # makes JUCE register a MIDI-controlled effect ('aumf'), and Logic finds an AU in a saved
    # project by its type, so every project made with 1.5.0 would report the plugin missing.
    # JUCE's AU wrapper still takes MIDI from a host that sends it to an effect; Logic sends
    # MIDI only to 'aumf', as it never could to 1.5.0. Changing this breaks saved projects.
    AU_MAIN_TYPE kAudioUnitType_Effect
    MICROPHONE_PERMISSION_ENABLED TRUE
    MICROPHONE_PERMISSION_TEXT "Soundshed Guitar needs microphone access to record and process live audio input."
    ${GUITARFX_IOS_APP_OPTIONS}

    # The name of your final executable
    # This is how it's listed in the DAW
    # This can be different from PROJECT_NAME and can have spaces!
    # You might want to use v${MAJOR_VERSION} here once you go to v2...
    PRODUCT_NAME "${PRODUCT_NAME}")

# Register the soundshed:// URL scheme (browser-to-app tone-sharing handoff) in the
# Standalone app's Info.plist, and only there: JUCE's PLIST_TO_MERGE goes into every
# format's plist, and a plugin bundle has no business claiming the scheme. juceaide writes
# the plist at configure time and CMake copies it into the bundle at generate time, so
# patching JUCE's generated copy here lands in the built app. plutil -replace keeps it the
# same however often this reconfigures.
if(APPLE AND TARGET ${PROJECT_NAME}_Standalone)
    get_target_property(_standalone_plist ${PROJECT_NAME}_Standalone MACOSX_BUNDLE_INFO_PLIST)
    execute_process(
        COMMAND /usr/bin/plutil -replace CFBundleURLTypes -xml
            "<array><dict><key>CFBundleURLName</key><string>${BUNDLE_ID}</string><key>CFBundleURLSchemes</key><array><string>soundshed</string></array></dict></array>"
            "${_standalone_plist}"
        RESULT_VARIABLE _plutil_result
        ERROR_VARIABLE _plutil_error)
    if(NOT _plutil_result EQUAL 0)
        message(FATAL_ERROR "Could not add the soundshed:// URL scheme to ${_standalone_plist}: ${_plutil_error}")
    endif()
endif()

# This lets us use our code in both the JUCE targets and our Test target
# Without running into ODR violations
add_library(SharedCode INTERFACE)

if(NOT SSG_MOBILE)
    clap_juce_extensions_plugin(TARGET "${PROJECT_NAME}"
        CLAP_ID "${BUNDLE_ID}"
        CLAP_FEATURES audio-effect)
endif()

# The WebView app's iOS minimum: the system WebKit is its browser, and color-mix() arrived
# in Safari (so iOS) 16.2. The libraries it links (the core, JUCE's shared code) build for
# the tree's 15.0, which an app with a higher minimum links without complaint. Xcode writes
# this into the app's MinimumOSVersion, so the App Store keeps it off older devices.
# A legacy build for an iOS 12 device (ios/build.sh legacy) lowers it to the tree's minimum,
# and accepts a UI that older WebKit draws wrongly.
set(GUITARFX_IOS_WEBVIEW_DEPLOYMENT_TARGET "16.2" CACHE STRING
    "Minimum iOS for Soundshed Guitar (the WebView app); the WebKit floor is 16.2")
if(IOS AND CMAKE_OSX_DEPLOYMENT_TARGET VERSION_LESS GUITARFX_IOS_WEBVIEW_DEPLOYMENT_TARGET)
    set_target_properties(${PROJECT_NAME}_Standalone PROPERTIES
        XCODE_ATTRIBUTE_IPHONEOS_DEPLOYMENT_TARGET "${GUITARFX_IOS_WEBVIEW_DEPLOYMENT_TARGET}")
endif()

# Enable fast math, C++20 and a few other target defaults
include(SharedCodeDefaults)


# JUCE-specific source files.  Shared DSP, presets, resources, models, network
# and utility code are now provided by the SoundshedGuitarCore library.
# Only the JUCE adapter and editor sources are compiled here.
set(CommonSourceFiles
    "${CMAKE_CURRENT_SOURCE_DIR}/source/Main.cpp"
    "${CMAKE_CURRENT_SOURCE_DIR}/source/AndroidAudioThread.h"
    "${CMAKE_CURRENT_SOURCE_DIR}/source/AndroidAudioThread.cpp"
    "${CMAKE_CURRENT_SOURCE_DIR}/source/AndroidUsbAudioPath.h"
    "${CMAKE_CURRENT_SOURCE_DIR}/source/AndroidUsbAudioPath.cpp"
    "${CMAKE_CURRENT_SOURCE_DIR}/source/JuceHostedPluginEffect.h"
    "${CMAKE_CURRENT_SOURCE_DIR}/source/JuceHostedPluginEffect.cpp"
    "${CMAKE_CURRENT_SOURCE_DIR}/source/ControllerMidiOutput.h"
    "${CMAKE_CURRENT_SOURCE_DIR}/source/JucePathConversion.h"
    "${CMAKE_CURRENT_SOURCE_DIR}/source/LaunchCurtain.h"
    "${CMAKE_CURRENT_SOURCE_DIR}/source/LaunchCurtain.cpp"
    "${CMAKE_CURRENT_SOURCE_DIR}/source/PluginProcessorAdapter.h"
    "${CMAKE_CURRENT_SOURCE_DIR}/source/PluginProcessorAdapter.cpp"
    "${CMAKE_CURRENT_SOURCE_DIR}/source/ProductInfo.h"
    "${CMAKE_CURRENT_SOURCE_DIR}/source/ProfileFolder.h"
    "${CMAKE_CURRENT_SOURCE_DIR}/source/StandaloneAudioSettings.h"
    "${CMAKE_CURRENT_SOURCE_DIR}/source/StandaloneAudioSettings.cpp"
    "${CMAKE_CURRENT_SOURCE_DIR}/source/StandaloneAudioSettingsMidi.cpp"
    "${CMAKE_CURRENT_SOURCE_DIR}/source/WindowChrome.h"
    "${CMAKE_CURRENT_SOURCE_DIR}/source/WindowChrome.cpp"
    "${CMAKE_CURRENT_SOURCE_DIR}/source/editor/SoundshedEditorBase.h"
    "${CMAKE_CURRENT_SOURCE_DIR}/source/editor/SoundshedEditorBase.cpp"
    "${CMAKE_CURRENT_SOURCE_DIR}/source/editor/StartupLog.h"
    "${CMAKE_CURRENT_SOURCE_DIR}/source/editor/StartupLog.cpp"
    "${CMAKE_CURRENT_SOURCE_DIR}/source/editor/UiResourcePrefetch.h"
    "${CMAKE_CURRENT_SOURCE_DIR}/source/editor/UiResourcePrefetch.cpp"
)
set(SourceFiles
    ${CommonSourceFiles}
    "${CMAKE_CURRENT_SOURCE_DIR}/source/PluginEditor.h"
    "${CMAKE_CURRENT_SOURCE_DIR}/source/PluginEditor.cpp"
)
target_sources(SharedCode INTERFACE ${SourceFiles})

target_include_directories(SharedCode INTERFACE ${CMAKE_CURRENT_SOURCE_DIR}/source)


# MacOS only: Cleans up folder and target organization on Xcode.
include(XcodePrettify)

# This is where you can set preprocessor definitions for JUCE and your plugin
target_compile_definitions(SharedCode
    INTERFACE

    # Use custom standalone app entry point (Main.cpp)
    JUCE_USE_CUSTOM_PLUGIN_STANDALONE_APP=1

    # JUCE_WEB_BROWSER and JUCE_USE_CURL off by default
    JUCE_WEB_BROWSER=1  # If you set this to 1, add `NEEDS_WEB_BROWSER TRUE` to the `juce_add_plugin` call
    JUCE_USE_CURL=0     # If you set this to 1, add `NEEDS_CURL TRUE` to the `juce_add_plugin` call
    JUCE_VST3_CAN_REPLACE_VST2=0
    JUCE_PLUGINHOST_VST3=${GUITARFX_PLUGINHOST_ENABLED}
    JUCE_PLUGINHOST_AU=${GUITARFX_PLUGINHOST_ENABLED}
    JUCE_PLUGINHOST_LV2=${GUITARFX_PLUGINHOST_ENABLED}
    
    # Enable ASIO on Windows. JUCE 8.0.11+ uses bundled ASIO sources by default.
    JUCE_ASIO=${GUITARFX_JUCE_ASIO_ENABLED}
    JUCE_ASIO_USE_EXTERNAL_SDK=${GUITARFX_JUCE_ASIO_USE_EXTERNAL_SDK}

    # Use WebView2 on Windows
    JUCE_USE_WIN_WEBVIEW2=1
    JUCE_USE_WIN_WEBVIEW2_WITH_STATIC_LINKING=1
    # WebView2 DevTools (F12, context menu) follow JUCE_DEBUG, so Release builds have them off.
    # Release used to force JUCE_DEBUG on to keep them, which also kept every jassert and leak
    # detector live in shipped builds. Use a Debug build, or the remote-debugging port
    # (tools/agent-ui-debug/README.md), which works in any configuration.
    GUITARFX_WKWEBVIEW_INLINE_MEDIA_PLAYBACK=${GUITARFX_WKWEBVIEW_INLINE_MEDIA_PLAYBACK}
    GUITARFX_WKWEBVIEW_DISABLE_MEDIA_USER_ACTION=${GUITARFX_WKWEBVIEW_DISABLE_MEDIA_USER_ACTION}


    # Uncomment if you are paying for a an Indie/Pro license or releasing under GPLv3
    # JUCE_DISPLAY_SPLASH_SCREEN=0

    # lets the app known if we're Debug or Release
    CMAKE_BUILD_TYPE="${CMAKE_BUILD_TYPE}"
    VERSION="${CURRENT_VERSION}"

    # JucePlugin_Name is for some reason doesn't use the nicer PRODUCT_NAME
    PRODUCT_NAME_WITHOUT_VERSION="Soundshed Guitar"

    # Android or iOS: the window fills the screen, one instance, no launch curtain
    SOUNDSHED_MOBILE=${SSG_MOBILE_DEFINE}
)

guitarfx_apply_legacy_plugin_hosting(SharedCode INTERFACE)

if(GUITARFX_JUCE_ASIO_USE_EXTERNAL_SDK)
    target_include_directories(SharedCode INTERFACE ${_guitarfx_asio_external_include_dirs})
endif()

# Link to any other modules you added (with juce_add_module) here!
# Usually JUCE modules must have PRIVATE visibility
# See https://github.com/juce-framework/JUCE/blob/master/docs/CMake%20API.md#juce_add_module
# However, with Pamplejuce, you'll link modules to SharedCode with INTERFACE visibility
# This allows the JUCE plugin targets and the Tests target to link against it
target_link_libraries(SharedCode
    INTERFACE
    SoundshedGuitarCore
    nlohmann_json::nlohmann_json
    juce_audio_utils
    juce_audio_processors
    juce_dsp
    juce_gui_basics
    juce_gui_extra
    juce::juce_recommended_config_flags
    guitarfx_lto_flags
    juce::juce_recommended_warning_flags)

# Link the JUCE plugin targets our SharedCode target
target_link_libraries("${PROJECT_NAME}" PRIVATE SharedCode)

# Nano Q's native UI as a second editor beside the WebView (cmake/NanoQUi.cmake), picked in the
# theme flyout (PluginProcessorAdapter::wantsNativeEditor). On for every desktop build (Windows,
# macOS, Linux), so it is always there to switch to. On Linux it is the only UI the app opens
# (PluginProcessorAdapter's NativeEditorOnly), so it cannot be turned off there. The JUCE iOS and
# Android builds stay on the WebView and are not shipped: mobile ships Nano Q's own apps
# (nanoq/ios, nanoq/android).
set(_soundshed_nanoq_ui_default ON)
if(SSG_MOBILE)
    set(_soundshed_nanoq_ui_default OFF)
endif()
if(APPLE AND NOT IOS)
    target_sources(SharedCode INTERFACE
        "${CMAKE_CURRENT_SOURCE_DIR}/source/MacQuitReason.h"
        "${CMAKE_CURRENT_SOURCE_DIR}/source/MacQuitReason.mm"
    )
    set_source_files_properties("${CMAKE_CURRENT_SOURCE_DIR}/source/MacQuitReason.mm" PROPERTIES
        SKIP_PRECOMPILE_HEADERS ON)
endif()

option(SOUNDSHED_NANOQ_UI "Build Nano Q's native UI as a second editor (desktop; the only UI on Linux)"
    ${_soundshed_nanoq_ui_default})
if(LINUX AND NOT SOUNDSHED_NANOQ_UI)
    message(FATAL_ERROR
        "SOUNDSHED_NANOQ_UI=OFF: the native UI is the only UI on Linux, so a Linux build needs it. "
        "Reconfigure with -DSOUNDSHED_NANOQ_UI=ON (an older build tree may have cached OFF).")
endif()
if(SOUNDSHED_NANOQ_UI)
    include(NanoQUi)
endif()

# Experimental Rust + Rune native editor host (source/RuneUiEditor.h). It loads the Rune UI library at
# run time; audio stays 100% inside JUCE. CMake does not build that library: tools/build-rune-ui.mjs does,
# for the build_* scripts, so a plain CMake build needs no Rust. Without the library the app offers no
# Rune UI.
set(_soundshed_rune_ui_default ON)
if(SSG_MOBILE)
    set(_soundshed_rune_ui_default OFF)
endif()
option(SOUNDSHED_RUNE_UI "Enable dynamic host for experimental Rust + Rune native UI (desktop)"
    ${_soundshed_rune_ui_default})
if(SOUNDSHED_RUNE_UI)
    target_sources(SharedCode INTERFACE
        "${CMAKE_CURRENT_SOURCE_DIR}/source/RuneUiEditor.h"
        "${CMAKE_CURRENT_SOURCE_DIR}/source/RuneUiEditor.cpp"
        "${CMAKE_CURRENT_SOURCE_DIR}/source/rune/RuneUiLibrary.h"
        "${CMAKE_CURRENT_SOURCE_DIR}/source/rune/RuneUiLibrary.cpp"
        "${CMAKE_CURRENT_SOURCE_DIR}/source/rune/RuneUiImpl.h"
        "${CMAKE_CURRENT_SOURCE_DIR}/source/rune/RuneUiCallbacks.cpp"
        "${CMAKE_CURRENT_SOURCE_DIR}/source/rune/RuneUiInput.h"
        "${CMAKE_CURRENT_SOURCE_DIR}/source/rune/RuneUiInput.cpp"
        "${CMAKE_CURRENT_SOURCE_DIR}/source/rune/RuneUiWin32Host.cpp"
        "${CMAKE_CURRENT_SOURCE_DIR}/source/rune/ScreenReader.h"
        "${CMAKE_CURRENT_SOURCE_DIR}/source/rune/ScreenReader.cpp"
    )
    if(APPLE)
        set(_rune_surface "${CMAKE_CURRENT_SOURCE_DIR}/source/RuneUiSurface_mac.mm")
        target_sources(SharedCode INTERFACE "${_rune_surface}")
        set_source_files_properties("${_rune_surface}" PROPERTIES
            SKIP_PRECOMPILE_HEADERS ON
            COMPILE_OPTIONS "-fobjc-arc")
        target_link_libraries(SharedCode INTERFACE "-framework Cocoa" "-framework QuartzCore")
    elseif(LINUX)
        find_package(X11 REQUIRED)
        target_sources(SharedCode INTERFACE "${CMAKE_CURRENT_SOURCE_DIR}/source/RuneUiSurface_linux.cpp")
        target_link_libraries(SharedCode INTERFACE X11::X11)
    endif()
    get_filename_component(_rune_crate_dir "${CMAKE_CURRENT_SOURCE_DIR}/../nano-rune" ABSOLUTE)
    target_compile_definitions(SharedCode INTERFACE
        SOUNDSHED_RUNE_UI=1
        "SOUNDSHED_RUNE_UI_DEV_CRATE_DIR=\"${_rune_crate_dir}\""
    )
endif()

# ── Copy core UI resources next to built artefacts ──────────────────────
# The WebView editor resolves resources from a "resources/ui/" directory
# relative to the executable.  We selectively copy the built UI output from
# core/ui (index.html, dist/, css/, images/, data/, assets/, metronome/)
# into the Standalone artefact directory after every build.
set(_UI_SRC_DIR "${CMAKE_CURRENT_SOURCE_DIR}/../core/ui")

# The parts of core/ui the iOS app ships (the same list as android/app/build.gradle.kts).
set(GUITARFX_IOS_UI_DIRS dist css images data assets metronome ui-components presets demo)

# Desktop Windows and macOS builds stage the runtime UI once, then each plugin target
# replaces its ui/ with that clean tree whenever the stage changes, so files deleted
# from core/ui do not linger in the bundles. Development-only node_modules, TypeScript,
# and tests never enter the staging directory.
set(_GUITARFX_STAGE_UI OFF)
if(WIN32 OR (APPLE AND NOT IOS))
    set(_GUITARFX_STAGE_UI ON)
endif()

if(_GUITARFX_STAGE_UI)
    set(_UI_STAGE_DIR "${CMAKE_CURRENT_BINARY_DIR}/ui-stage")
    set(_UI_STAGE_STAMP "${CMAKE_CURRENT_BINARY_DIR}/ui-stage.stamp")
    set(_UI_STAGE_COMMANDS)

    foreach(_dir IN LISTS GUITARFX_IOS_UI_DIRS)
        list(APPEND _UI_STAGE_COMMANDS
            COMMAND ${CMAKE_COMMAND} -E copy_directory "${_UI_SRC_DIR}/${_dir}" "${_UI_STAGE_DIR}/${_dir}")
        file(GLOB_RECURSE _UI_STAGE_INPUTS_${_dir} CONFIGURE_DEPENDS
            LIST_DIRECTORIES false
            "${_UI_SRC_DIR}/${_dir}/*")
        list(APPEND _UI_STAGE_INPUTS ${_UI_STAGE_INPUTS_${_dir}})
    endforeach()

    list(APPEND _UI_STAGE_INPUTS
        "${_UI_SRC_DIR}/index.html"
        "${_GUITARFX_GENERATED_UI_DIR}/build-flags.js")
    add_custom_command(
        OUTPUT "${_UI_STAGE_STAMP}"
        COMMAND ${CMAKE_COMMAND} -E rm -rf "${_UI_STAGE_DIR}"
        COMMAND ${CMAKE_COMMAND} -E make_directory "${_UI_STAGE_DIR}"
        ${_UI_STAGE_COMMANDS}
        COMMAND ${CMAKE_COMMAND} -E copy_if_different "${_UI_SRC_DIR}/index.html" "${_UI_STAGE_DIR}/index.html"
        COMMAND ${CMAKE_COMMAND} -E copy_if_different
                "${_GUITARFX_GENERATED_UI_DIR}/build-flags.js" "${_UI_STAGE_DIR}/build-flags.js"
        COMMAND ${CMAKE_COMMAND}
            -DUI_STAGE_DIR=${_UI_STAGE_DIR}
            -DUI_STAGE_STAMP=${_UI_STAGE_STAMP}
            -P "${CMAKE_CURRENT_LIST_DIR}/cmake/WriteUiStageStamp.cmake"
        DEPENDS
            ${_UI_STAGE_INPUTS}
            "${CMAKE_CURRENT_LIST_DIR}/cmake/WriteUiStageStamp.cmake"
            "${CMAKE_CURRENT_LIST_DIR}/cmake/SyncUiResources.cmake"
        COMMENT "Staging runtime UI resources"
        VERBATIM)
    add_custom_target(SoundshedStageUiResources DEPENDS "${_UI_STAGE_STAMP}")

    if(TARGET SoundshedGuitarCoreUiBuild)
        add_dependencies(SoundshedStageUiResources SoundshedGuitarCoreUiBuild)
    endif()
endif()

# Helper: create a post-build step that copies the runtime UI bundle for a
# given JUCE format target.
function(soundshed_copy_ui_resources FORMAT_TARGET)
    if(NOT TARGET ${FORMAT_TARGET})
        return()
    endif()

    if(IOS)
        # An iOS bundle is flat, the executable at its root, so ui/ goes there too and
        # PluginProcessorAdapter::locateAssetsRoot looks beside the executable. Not
        # resources/ui: a root directory called "resources" makes codesign take an iOS
        # bundle for a macOS one ("code object is not signed at all").
        set(_dst_base "$<TARGET_BUNDLE_DIR:${FORMAT_TARGET}>/ui")
    elseif(APPLE)
        set(_dst_base "$<TARGET_BUNDLE_DIR:${FORMAT_TARGET}>/Contents/Resources/ui")
    else()
        set(_dst_base "$<TARGET_FILE_DIR:${FORMAT_TARGET}>/resources/ui")
    endif()

    if(IOS)
        # Only what ships, as Android's stageUiAssets does: the whole of core/ui
        # includes node_modules, the TypeScript sources and the tests, which an app
        # bundle has to carry to the device and sign file by file.
        if(TARGET SoundshedGuitarCoreUiBuild)
            add_dependencies(${FORMAT_TARGET} SoundshedGuitarCoreUiBuild)
        endif()
        set(_copy_commands)
        foreach(_dir IN LISTS GUITARFX_IOS_UI_DIRS)
            list(APPEND _copy_commands
                COMMAND ${CMAKE_COMMAND} -E copy_directory "${_UI_SRC_DIR}/${_dir}" "${_dst_base}/${_dir}")
        endforeach()

        add_custom_command(TARGET ${FORMAT_TARGET} POST_BUILD
            COMMENT "Copying core UI resources for ${FORMAT_TARGET}"
            ${_copy_commands}
            COMMAND ${CMAKE_COMMAND} -E copy_if_different "${_UI_SRC_DIR}/index.html" "${_dst_base}/index.html"
            COMMAND ${CMAKE_COMMAND} -E copy_if_different "${_GUITARFX_GENERATED_UI_DIR}/build-flags.js" "${_dst_base}/build-flags.js"
        )
    elseif(_GUITARFX_STAGE_UI)
        add_dependencies(${FORMAT_TARGET} SoundshedStageUiResources)
        add_custom_command(TARGET ${FORMAT_TARGET} POST_BUILD
            COMMENT "Checking staged UI resources for ${FORMAT_TARGET}"
            COMMAND ${CMAKE_COMMAND}
                -DUI_STAGE_DIR=${_UI_STAGE_DIR}
                -DUI_DESTINATION_DIR=${_dst_base}
                -DUI_STAGE_STAMP=${_UI_STAGE_STAMP}
                -P "${CMAKE_CURRENT_FUNCTION_LIST_DIR}/cmake/SyncUiResources.cmake"
        )
    else()
        if(TARGET SoundshedGuitarCoreUiBuild)
            add_dependencies(${FORMAT_TARGET} SoundshedGuitarCoreUiBuild)
        endif()
        add_custom_command(TARGET ${FORMAT_TARGET} POST_BUILD
            COMMENT "Copying core UI resources for ${FORMAT_TARGET}"
            COMMAND ${CMAKE_COMMAND} -E copy_directory "${_UI_SRC_DIR}" "${_dst_base}"
            COMMAND ${CMAKE_COMMAND} -E copy_if_different "${_GUITARFX_GENERATED_UI_DIR}/build-flags.js" "${_dst_base}/build-flags.js"
        )
    endif()

  #  if(APPLE)
        # For non-standalone target bundles, remove microphone permissions from Info.plist
        # to prevent macOS from repeatedly asking for microphone access when loaded inside a DAW.
   #     if(NOT FORMAT_TARGET STREQUAL "${PROJECT_NAME}_Standalone")
   #         add_custom_command(TARGET ${FORMAT_TARGET} POST_BUILD
   #             COMMENT "Removing NSMicrophoneUsageDescription from ${FORMAT_TARGET} Info.plist"
   #             COMMAND /usr/bin/plutil -remove NSMicrophoneUsageDescription "$<TARGET_BUNDLE_DIR:${FORMAT_TARGET}>/Contents/Info.plist" || true
   #         )
   #     endif()
   # endif()

endfunction()

# On Android the UI is packaged as APK assets by Gradle (see android/), not
# copied next to a binary, so none of these post-build steps apply.
if(NOT CMAKE_SYSTEM_NAME STREQUAL "Android")
    soundshed_copy_ui_resources(${PROJECT_NAME}_Standalone)
    soundshed_copy_ui_resources(${PROJECT_NAME}_VST3)
    soundshed_copy_ui_resources(${PROJECT_NAME}_AU)
    soundshed_copy_ui_resources(${PROJECT_NAME}_CLAP)
    soundshed_copy_ui_resources(${PROJECT_NAME}_AAX)
    soundshed_copy_ui_resources(${PROJECT_NAME}_LV2)
endif()

# Umbrella targets so MSBuild builds and links all requested formats in parallel.
# Passing multiple --target arguments to `cmake --build` emits `/t:A;B;C` on Visual
# Studio generators, which MSBuild executes strictly serially.
if(NOT SSG_MOBILE)
    set(_guitarfx_desktop_format_targets)
    foreach(_fmt Standalone VST3 CLAP AU AAX LV2)
        if(TARGET ${PROJECT_NAME}_${_fmt})
            list(APPEND _guitarfx_desktop_format_targets ${PROJECT_NAME}_${_fmt})
        endif()
    endforeach()
    if(_guitarfx_desktop_format_targets)
        add_custom_target(${PROJECT_NAME}_DesktopFormats
            DEPENDS ${_guitarfx_desktop_format_targets})
        set_target_properties(${PROJECT_NAME}_DesktopFormats PROPERTIES FOLDER "GuitarFX")
    endif()

    set(_guitarfx_plugin_format_targets)
    foreach(_fmt VST3 CLAP)
        if(TARGET ${PROJECT_NAME}_${_fmt})
            list(APPEND _guitarfx_plugin_format_targets ${PROJECT_NAME}_${_fmt})
        endif()
    endforeach()
    if(_guitarfx_plugin_format_targets)
        add_custom_target(${PROJECT_NAME}_PluginFormats
            DEPENDS ${_guitarfx_plugin_format_targets})
        set_target_properties(${PROJECT_NAME}_PluginFormats PROPERTIES FOLDER "GuitarFX")
    endif()
endif()

# Propagate IPP availability to the JUCE shared code and core DSP library.
if(GUITARFX_IPP_AVAILABLE)
    guitarfx_enable_ipp_for_target(SharedCode)
    guitarfx_enable_ipp_for_target(SoundshedGuitarCore)
endif()

# Everything related to the tests target
if(WIN32)
    enable_testing()

    add_executable(HostedPluginGrapheneStateTests
        "${CMAKE_CURRENT_SOURCE_DIR}/tests/HostedPluginGrapheneStateTests.cpp"
        "${CMAKE_CURRENT_SOURCE_DIR}/source/JuceHostedPluginEffect.cpp"
        "${CMAKE_CURRENT_SOURCE_DIR}/source/JuceHostedPluginEffect.h"
    )

    target_include_directories(HostedPluginGrapheneStateTests
        PRIVATE
            "${CMAKE_CURRENT_SOURCE_DIR}/source"
    )

    target_compile_definitions(HostedPluginGrapheneStateTests
        PRIVATE
            JUCE_PLUGINHOST_VST3=1
            JUCE_VST3_CAN_REPLACE_VST2=0
            GUITARFX_ENABLE_PLUGIN_HOST_TEST_API=1
    )

    target_link_libraries(HostedPluginGrapheneStateTests
        PRIVATE
            SoundshedGuitarCore
            nlohmann_json::nlohmann_json
            juce_audio_utils
            juce_audio_processors
            juce_dsp
            juce_gui_basics
            juce_gui_extra
            juce::juce_recommended_config_flags
            guitarfx_lto_flags
            juce::juce_recommended_warning_flags
    )

    set_target_properties(HostedPluginGrapheneStateTests PROPERTIES
        CXX_STANDARD 20
        CXX_STANDARD_REQUIRED ON
        FOLDER "GuitarFX/Tests"
    )

    add_test(NAME HostedPluginGrapheneStateTests COMMAND HostedPluginGrapheneStateTests)
    set_tests_properties(HostedPluginGrapheneStateTests PROPERTIES SKIP_RETURN_CODE 77)

    # Unlike the Graphene tests, this one drives a stub AudioPluginInstance, so it runs on
    # any machine and is never skipped.
    add_executable(HostedPluginStateCaptureTests
        "${CMAKE_CURRENT_SOURCE_DIR}/tests/HostedPluginStateCaptureTests.cpp"
        "${CMAKE_CURRENT_SOURCE_DIR}/source/JuceHostedPluginEffect.cpp"
        "${CMAKE_CURRENT_SOURCE_DIR}/source/JuceHostedPluginEffect.h"
    )

    target_include_directories(HostedPluginStateCaptureTests
        PRIVATE
            "${CMAKE_CURRENT_SOURCE_DIR}/source"
    )

    target_compile_definitions(HostedPluginStateCaptureTests
        PRIVATE
            JUCE_PLUGINHOST_VST3=1
            JUCE_VST3_CAN_REPLACE_VST2=0
            JUCE_MODAL_LOOPS_PERMITTED=1
            GUITARFX_ENABLE_PLUGIN_HOST_TEST_API=1
    )
    guitarfx_apply_legacy_plugin_hosting(HostedPluginStateCaptureTests PRIVATE)

    target_link_libraries(HostedPluginStateCaptureTests
        PRIVATE
            SoundshedGuitarCore
            nlohmann_json::nlohmann_json
            juce_audio_utils
            juce_audio_processors
            juce_dsp
            juce_gui_basics
            juce_gui_extra
            juce::juce_recommended_config_flags
            guitarfx_lto_flags
            juce::juce_recommended_warning_flags
    )

    set_target_properties(HostedPluginStateCaptureTests PROPERTIES
        CXX_STANDARD 20
        CXX_STANDARD_REQUIRED ON
        FOLDER "GuitarFX/Tests"
    )

    add_test(NAME HostedPluginStateCaptureTests COMMAND HostedPluginStateCaptureTests)

    # One set of plugin formats shared by every Plugin Host. Loads a path that does not exist,
    # so it needs no installed plugin. LV2 is on, as in the app, since it is the costly format.
    add_executable(HostedPluginFormatSharingTests
        "${CMAKE_CURRENT_SOURCE_DIR}/tests/HostedPluginFormatSharingTests.cpp"
        "${CMAKE_CURRENT_SOURCE_DIR}/source/JuceHostedPluginEffect.cpp"
        "${CMAKE_CURRENT_SOURCE_DIR}/source/JuceHostedPluginEffect.h"
    )

    target_include_directories(HostedPluginFormatSharingTests
        PRIVATE
            "${CMAKE_CURRENT_SOURCE_DIR}/source"
    )

    target_compile_definitions(HostedPluginFormatSharingTests
        PRIVATE
            JUCE_PLUGINHOST_VST3=1
            JUCE_PLUGINHOST_LV2=1
            JUCE_VST3_CAN_REPLACE_VST2=0
            GUITARFX_ENABLE_PLUGIN_HOST_TEST_API=1
            _CRT_SECURE_NO_WARNINGS
    )
    guitarfx_apply_legacy_plugin_hosting(HostedPluginFormatSharingTests PRIVATE)

    target_link_libraries(HostedPluginFormatSharingTests
        PRIVATE
            SoundshedGuitarCore
            nlohmann_json::nlohmann_json
            juce_audio_utils
            juce_audio_processors
            juce_dsp
            juce_gui_basics
            juce_gui_extra
            juce::juce_recommended_config_flags
            guitarfx_lto_flags
            juce::juce_recommended_warning_flags
    )

    set_target_properties(HostedPluginFormatSharingTests PROPERTIES
        CXX_STANDARD 20
        CXX_STANDARD_REQUIRED ON
        FOLDER "GuitarFX/Tests"
    )

    add_test(NAME HostedPluginFormatSharingTests COMMAND HostedPluginFormatSharingTests)

    # Notes from a Guitar to MIDI node into a hosted instrument, against a stub instrument.
    add_executable(HostedPluginNoteInputTests
        "${CMAKE_CURRENT_SOURCE_DIR}/tests/HostedPluginNoteInputTests.cpp"
        "${CMAKE_CURRENT_SOURCE_DIR}/source/JuceHostedPluginEffect.cpp"
        "${CMAKE_CURRENT_SOURCE_DIR}/source/JuceHostedPluginEffect.h"
    )

    target_include_directories(HostedPluginNoteInputTests
        PRIVATE
            "${CMAKE_CURRENT_SOURCE_DIR}/source"
    )

    target_compile_definitions(HostedPluginNoteInputTests
        PRIVATE
            JUCE_PLUGINHOST_VST3=1
            JUCE_VST3_CAN_REPLACE_VST2=0
            GUITARFX_ENABLE_PLUGIN_HOST_TEST_API=1
            _CRT_SECURE_NO_WARNINGS
    )

    target_link_libraries(HostedPluginNoteInputTests
        PRIVATE
            SoundshedGuitarCore
            nlohmann_json::nlohmann_json
            juce_audio_utils
            juce_audio_processors
            juce_dsp
            juce_gui_basics
            juce_gui_extra
            juce::juce_recommended_config_flags
            guitarfx_lto_flags
            juce::juce_recommended_warning_flags
    )

    set_target_properties(HostedPluginNoteInputTests PROPERTIES
        CXX_STANDARD 20
        CXX_STANDARD_REQUIRED ON
        FOLDER "GuitarFX/Tests"
    )

    add_test(NAME HostedPluginNoteInputTests COMMAND HostedPluginNoteInputTests)

    add_executable(HostedPluginBatchScanTests
        "${CMAKE_CURRENT_SOURCE_DIR}/tests/HostedPluginBatchScanTests.cpp"
        "${CMAKE_CURRENT_SOURCE_DIR}/source/JuceHostedPluginEffect.cpp"
        "${CMAKE_CURRENT_SOURCE_DIR}/source/JuceHostedPluginEffect.h"
    )

    target_include_directories(HostedPluginBatchScanTests
        PRIVATE
            "${CMAKE_CURRENT_SOURCE_DIR}/source"
    )

    target_compile_definitions(HostedPluginBatchScanTests
        PRIVATE
            JUCE_PLUGINHOST_VST3=1
            JUCE_PLUGINHOST_LV2=1
            JUCE_VST3_CAN_REPLACE_VST2=0
            JUCE_MODAL_LOOPS_PERMITTED=1
            GUITARFX_ENABLE_PLUGIN_HOST_TEST_API=1
            _CRT_SECURE_NO_WARNINGS
    )
    guitarfx_apply_legacy_plugin_hosting(HostedPluginBatchScanTests PRIVATE)

    target_link_libraries(HostedPluginBatchScanTests
        PRIVATE
            SoundshedGuitarCore
            nlohmann_json::nlohmann_json
            juce_audio_utils
            juce_audio_processors
            juce_dsp
            juce_gui_basics
            juce_gui_extra
            juce::juce_recommended_config_flags
            guitarfx_lto_flags
            juce::juce_recommended_warning_flags
    )

    set_target_properties(HostedPluginBatchScanTests PROPERTIES
        CXX_STANDARD 20
        CXX_STANDARD_REQUIRED ON
        FOLDER "GuitarFX/Tests"
    )

    add_test(NAME HostedPluginBatchScanTests COMMAND HostedPluginBatchScanTests)
    set_tests_properties(HostedPluginBatchScanTests PROPERTIES
        SKIP_RETURN_CODE 77
        LABELS "pluginscan"
        TIMEOUT 600
    )

    # How many hosted plugins a chain holds, series and split, with audio running. Loads real
    # plugins from this machine and takes minutes, so it is built on demand and not registered
    # with ctest. See the header of the source file for its arguments.
    add_executable(HostedPluginChainStressTests
        "${CMAKE_CURRENT_SOURCE_DIR}/tests/HostedPluginChainStressTests.cpp"
        "${CMAKE_CURRENT_SOURCE_DIR}/source/JuceHostedPluginEffect.cpp"
        "${CMAKE_CURRENT_SOURCE_DIR}/source/JuceHostedPluginEffect.h"
    )

    target_include_directories(HostedPluginChainStressTests
        PRIVATE
            "${CMAKE_CURRENT_SOURCE_DIR}/source"
    )

    target_compile_definitions(HostedPluginChainStressTests
        PRIVATE
            JUCE_PLUGINHOST_VST3=1
            JUCE_PLUGINHOST_LV2=1
            JUCE_VST3_CAN_REPLACE_VST2=0
            JUCE_MODAL_LOOPS_PERMITTED=1
            GUITARFX_ENABLE_PLUGIN_HOST_TEST_API=1
            _CRT_SECURE_NO_WARNINGS
    )
    guitarfx_apply_legacy_plugin_hosting(HostedPluginChainStressTests PRIVATE)

    target_link_libraries(HostedPluginChainStressTests
        PRIVATE
            SoundshedGuitarCore
            nlohmann_json::nlohmann_json
            juce_audio_utils
            juce_audio_processors
            juce_dsp
            juce_gui_basics
            juce_gui_extra
            juce::juce_recommended_config_flags
            guitarfx_lto_flags
            juce::juce_recommended_warning_flags
    )

    set_target_properties(HostedPluginChainStressTests PROPERTIES
        CXX_STANDARD 20
        CXX_STANDARD_REQUIRED ON
        FOLDER "GuitarFX/Tests"
    )

    add_executable(NamCalibrationProbeGatewayTests
        "${CMAKE_CURRENT_SOURCE_DIR}/tests/NamCalibrationProbeGatewayTests.cpp"
        "${CMAKE_CURRENT_SOURCE_DIR}/source/JuceHostedPluginEffect.cpp"
        "${CMAKE_CURRENT_SOURCE_DIR}/source/JuceHostedPluginEffect.h"
    )

    target_include_directories(NamCalibrationProbeGatewayTests
        PRIVATE
            "${CMAKE_CURRENT_SOURCE_DIR}/source"
            "${CMAKE_CURRENT_SOURCE_DIR}/../core/tests"
    )

    target_compile_definitions(NamCalibrationProbeGatewayTests
        PRIVATE
            JUCE_PLUGINHOST_VST3=1
            JUCE_VST3_CAN_REPLACE_VST2=0
            GUITARFX_ENABLE_PLUGIN_HOST_TEST_API=1
            GUITARFX_TEST_RESOURCES_DIR="${CMAKE_CURRENT_SOURCE_DIR}/../core/tests/testdata"
    )

    target_link_libraries(NamCalibrationProbeGatewayTests
        PRIVATE
            SoundshedGuitarCore
            nlohmann_json::nlohmann_json
            juce_audio_utils
            juce_audio_processors
            juce_dsp
            juce_gui_basics
            juce_gui_extra
            juce::juce_recommended_config_flags
            guitarfx_lto_flags
            juce::juce_recommended_warning_flags
    )

    set_target_properties(NamCalibrationProbeGatewayTests PROPERTIES
        CXX_STANDARD 20
        CXX_STANDARD_REQUIRED ON
        FOLDER "GuitarFX/Tests"
    )

    add_test(NAME NamCalibrationProbeGatewayTests COMMAND NamCalibrationProbeGatewayTests)
    set_tests_properties(NamCalibrationProbeGatewayTests PROPERTIES
        SKIP_RETURN_CODE 77
        TIMEOUT 900
    )

    # The WebView2 profile folder helpers (source/WebView2UserData.h): plain juce::File
    # work with no plugin or DSP dependency, so it runs on any machine.
    add_executable(WebView2UserDataTests
        "${CMAKE_CURRENT_SOURCE_DIR}/tests/WebView2UserDataTests.cpp"
        "${CMAKE_CURRENT_SOURCE_DIR}/source/WebView2UserData.h"
    )

    target_include_directories(WebView2UserDataTests
        PRIVATE
            "${CMAKE_CURRENT_SOURCE_DIR}/source"
    )

    target_link_libraries(WebView2UserDataTests
        PRIVATE
            juce_core
            juce::juce_recommended_config_flags
            juce::juce_recommended_warning_flags
    )

    set_target_properties(WebView2UserDataTests PROPERTIES
        CXX_STANDARD 20
        CXX_STANDARD_REQUIRED ON
        FOLDER "GuitarFX/Tests"
    )

    add_test(NAME WebView2UserDataTests COMMAND WebView2UserDataTests)

    # The juce::File <-> std::filesystem::path crossing (source/JucePathConversion.h) on
    # folders named outside plain ASCII. Header-only on both sides, so no core library.
    add_executable(JucePathConversionTests
        "${CMAKE_CURRENT_SOURCE_DIR}/tests/JucePathConversionTests.cpp"
        "${CMAKE_CURRENT_SOURCE_DIR}/source/JucePathConversion.h"
    )

    target_include_directories(JucePathConversionTests
        PRIVATE
            "${CMAKE_CURRENT_SOURCE_DIR}/source"
            "${CMAKE_CURRENT_SOURCE_DIR}/../core/src"
    )

    target_link_libraries(JucePathConversionTests
        PRIVATE
            juce_core
            juce::juce_recommended_config_flags
            juce::juce_recommended_warning_flags
    )

    set_target_properties(JucePathConversionTests PROPERTIES
        CXX_STANDARD 20
        CXX_STANDARD_REQUIRED ON
        FOLDER "GuitarFX/Tests"
    )

    add_test(NAME JucePathConversionTests COMMAND JucePathConversionTests)

    # Offline renderer that automates external plugins' transpose parameter for
    # the transpose benchmark (see tools/transpose-benchmark/). Not a ctest.
    add_executable(TransposeExternalRender
        "${CMAKE_CURRENT_SOURCE_DIR}/tests/TransposeExternalRenderTool.cpp"
        "${CMAKE_CURRENT_SOURCE_DIR}/source/JuceHostedPluginEffect.cpp"
        "${CMAKE_CURRENT_SOURCE_DIR}/source/JuceHostedPluginEffect.h"
    )

    target_include_directories(TransposeExternalRender
        PRIVATE
            "${CMAKE_CURRENT_SOURCE_DIR}/source"
    )

    target_compile_definitions(TransposeExternalRender
        PRIVATE
            JUCE_PLUGINHOST_VST3=1
            JUCE_VST3_CAN_REPLACE_VST2=0
            JUCE_MODAL_LOOPS_PERMITTED=1
            GUITARFX_ENABLE_PLUGIN_HOST_TEST_API=1
            GUITARFX_DEMO_AUDIO_DIR="${CMAKE_CURRENT_SOURCE_DIR}/../core/ui/demo"
    )

    target_link_libraries(TransposeExternalRender
        PRIVATE
            SoundshedGuitarCore
            nlohmann_json::nlohmann_json
            juce_audio_utils
            juce_audio_processors
            juce_dsp
            juce_gui_basics
            juce_gui_extra
            juce::juce_recommended_config_flags
            guitarfx_lto_flags
            juce::juce_recommended_warning_flags
    )

    set_target_properties(TransposeExternalRender PROPERTIES
        CXX_STANDARD 20
        CXX_STANDARD_REQUIRED ON
        FOLDER "GuitarFX/Tools"
    )
endif()

if(APPLE AND NOT IOS)
    enable_testing()

    add_executable(HostedPluginBatchScanTests
        "${CMAKE_CURRENT_SOURCE_DIR}/tests/HostedPluginBatchScanTests.cpp"
        "${CMAKE_CURRENT_SOURCE_DIR}/source/JuceHostedPluginEffect.cpp"
        "${CMAKE_CURRENT_SOURCE_DIR}/source/JuceHostedPluginEffect.h"
    )

    target_include_directories(HostedPluginBatchScanTests
        PRIVATE
            "${CMAKE_CURRENT_SOURCE_DIR}/source"
    )

    target_compile_definitions(HostedPluginBatchScanTests
        PRIVATE
            JUCE_PLUGINHOST_VST3=1
            JUCE_PLUGINHOST_AU=1
            JUCE_VST3_CAN_REPLACE_VST2=0
            JUCE_MODAL_LOOPS_PERMITTED=1
            GUITARFX_ENABLE_PLUGIN_HOST_TEST_API=1
    )

    target_link_libraries(HostedPluginBatchScanTests
        PRIVATE
            SoundshedGuitarCore
            nlohmann_json::nlohmann_json
            juce_audio_utils
            juce_audio_processors
            juce_dsp
            juce_gui_basics
            juce_gui_extra
            juce::juce_recommended_config_flags
            guitarfx_lto_flags
            juce::juce_recommended_warning_flags
    )

    set_target_properties(HostedPluginBatchScanTests PROPERTIES
        CXX_STANDARD 20
        CXX_STANDARD_REQUIRED ON
        FOLDER "GuitarFX/Tests"
    )

    add_test(NAME HostedPluginBatchScanTests COMMAND HostedPluginBatchScanTests)
    set_tests_properties(HostedPluginBatchScanTests PROPERTIES
        SKIP_RETURN_CODE 77
        LABELS "pluginscan"
        TIMEOUT 600
    )
endif()

# A separate target for Benchmarks (keeps the Tests target fast)
# include(Benchmarks)

# Output some config for CI (like our PRODUCT_NAME)
include(GitHubENV)

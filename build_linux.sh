#!/usr/bin/env bash
# build_linux.sh — Build Soundshed Guitar for Linux and stage a distribution folder.
#
# Usage: ./build_linux.sh [options]
#   --arch <arch>      Target architecture: native, x64, arm64, or all (default: native)
#   --jobs <n>         Parallel jobs for Standalone/VST3/CLAP builds (default: nproc or 1)
#   --lv2-jobs <n>     Parallel jobs for LV2 build (default: 1)
#   --skip-ts          Skip the TypeScript/UI build step
#   --skip-configure   Skip the CMake configure step
#   --skip-build       Skip CMake build step (only re-stage artifacts)
#   --no-lv2           Skip building and staging the LV2 plugin bundle
#   --no-rune          Leave out the Rune UI (the default one), the one part that needs Rust
#                      (https://rustup.rs); the app then opens the Standard UI
#   --no-zip           Skip creation of a .zip archive of the distribution
#   --lv2, --zip       Accepted for older callers (CI, README); both are on by default
#   --dist-dir <p>     Override the output staging directory (default: linux-dist-<arch>)
#   --build-dir <p>    Override the CMake build directory (default: juce/builds-linux-<arch>)
#   --toolchain-file <p>
#                     Override the CMake toolchain file for cross-compiles
#   --help             Show this help text

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR"

if [[ "$(uname -s)" != "Linux" ]]; then
    echo "This script must be run on Linux." >&2
    exit 1
fi

# Prevent overlapping runs from racing on the same build directory.
if command -v flock >/dev/null 2>&1; then
    BUILD_LOCK_FILE="/tmp/soundshed-guitar-build_linux.lock"
    exec 9>"${BUILD_LOCK_FILE}"
    if ! flock -n 9; then
        echo "Another build_linux.sh process is already running for this repository." >&2
        echo "Wait for it to finish, or terminate it before starting a new build." >&2
        exit 1
    fi
fi

SKIP_TS=false
SKIP_CONFIGURE=false
SKIP_BUILD=false
BUILD_LV2=true
BUILD_RUNE=true
BUILD_ZIP=true
ARCH_REQUEST="native"
DIST_DIR_OVERRIDE=""
BUILD_DIR_OVERRIDE=""
TOOLCHAIN_FILE_OVERRIDE=""
BUILD_JOBS="${GUITARFX_BUILD_JOBS:-}"
LV2_BUILD_JOBS="${GUITARFX_LV2_BUILD_JOBS:-1}"
PRODUCT="Soundshed Guitar"
LINUX_STANDALONE_DIR_NAME="soundshed-guitar"
LINUX_STANDALONE_EXECUTABLE_NAME="soundshed-guitar"
CLAP_BUNDLE_DIR_NAME="${PRODUCT// /}.clap"
VERSION="$(cat "${SCRIPT_DIR}/juce/VERSION" 2>/dev/null || echo "1.0.0")"
UI_DIR="${SCRIPT_DIR}/core/ui"
JUCE_SUBMODULE_DIR="${SCRIPT_DIR}/juce/JUCE"
CLAP_EXTENSIONS_DIR="${SCRIPT_DIR}/juce/modules/clap-juce-extensions"
UI_ALREADY_BUILT=false

print_usage() {
        cat <<'EOF'
Usage: ./build_linux.sh [options]
    --arch <arch>      Target architecture: native, x64, arm64, or all (default: native)
    --jobs <n>         Parallel jobs for Standalone/VST3/CLAP builds (default: nproc or 1)
    --lv2-jobs <n>     Parallel jobs for LV2 build (default: 1)
    --skip-ts          Skip the TypeScript/UI build step
    --skip-configure   Skip the CMake configure step
    --skip-build       Skip CMake build step (only re-stage artifacts)
    --no-lv2           Skip building and staging the LV2 plugin bundle
    --no-rune          Leave out the Rune UI (the default one), the one part that needs Rust
                       (https://rustup.rs); the app then opens the Standard UI
    --no-zip           Skip creation of a .zip archive of the distribution
    --dist-dir <p>     Override the output staging directory (default: linux-dist-<arch>)
    --build-dir <p>    Override the CMake build directory (default: juce/builds-linux-<arch>)
    --toolchain-file <p>
                                        Override the CMake toolchain file for cross-compiles
    --help             Show this help text
EOF
}

normalize_arch() {
    local value="${1:-}"

    value="$(printf '%s' "$value" | tr '[:upper:]' '[:lower:]')"

    case "$value" in
        native|host)
            printf '%s\n' "native"
            ;;
        all|both)
            printf '%s\n' "all"
            ;;
        x64|x86_64|amd64)
            printf '%s\n' "x64"
            ;;
        arm64|aarch64)
            printf '%s\n' "arm64"
            ;;
        *)
            echo "Unsupported architecture: $1" >&2
            exit 1
            ;;
    esac
}

detect_host_arch() {
    normalize_arch "$(uname -m)"
}

default_build_dir_for_arch() {
    printf '%s\n' "${SCRIPT_DIR}/juce/builds-linux-$1"
}

default_dist_dir_for_arch() {
    printf '%s\n' "${SCRIPT_DIR}/linux-dist-$1"
}

default_toolchain_file_for_arch() {
    printf '%s\n' "${SCRIPT_DIR}/cmake/toolchains/linux-$1.cmake"
}

cross_compiler_prefix_for_arch() {
    case "$1" in
        x64) printf '%s\n' "x86_64-linux-gnu" ;;
        arm64) printf '%s\n' "aarch64-linux-gnu" ;;
        *) return 1 ;;
    esac
}

resolve_arch_dir() {
    local override_path="$1"
    local default_path="$2"
    local target_arch="$3"
    local requested_arch="$4"

    if [[ -z "$override_path" ]]; then
        printf '%s\n' "$default_path"
        return
    fi

    if [[ "$requested_arch" == "all" ]]; then
        printf '%s\n' "${override_path}-${target_arch}"
        return
    fi

    printf '%s\n' "$override_path"
}

resolve_toolchain_file() {
    local target_arch="$1"
    local host_arch="$2"

    if [[ -n "$TOOLCHAIN_FILE_OVERRIDE" ]]; then
        printf '%s\n' "$TOOLCHAIN_FILE_OVERRIDE"
        return
    fi

    if [[ "$target_arch" == "$host_arch" ]]; then
        return
    fi

    local default_toolchain
    default_toolchain="$(default_toolchain_file_for_arch "$target_arch")"
    if [[ -f "$default_toolchain" ]]; then
        printf '%s\n' "$default_toolchain"
    fi
}

ensure_cross_toolchain_ready() {
    local target_arch="$1"
    local toolchain_file="$2"

    if [[ -z "$toolchain_file" ]]; then
        echo "" >&2
        echo "✗ Cross-compiling for ${target_arch} requires a toolchain file." >&2
        echo "  Pass --toolchain-file, or use the repo defaults under cmake/toolchains/." >&2
        exit 1
    fi

    if [[ ! -f "$toolchain_file" ]]; then
        echo "" >&2
        echo "✗ Toolchain file not found: ${toolchain_file}" >&2
        exit 1
    fi

    local compiler_prefix
    compiler_prefix="$(cross_compiler_prefix_for_arch "$target_arch")"

    if ! command -v "${compiler_prefix}-gcc" >/dev/null 2>&1; then
        echo "" >&2
        echo "✗ Missing cross compiler: ${compiler_prefix}-gcc" >&2
        echo "  Install the ${target_arch} cross toolchain, then rerun this script." >&2
        exit 1
    fi

    if ! command -v "${compiler_prefix}-g++" >/dev/null 2>&1; then
        echo "" >&2
        echo "✗ Missing cross compiler: ${compiler_prefix}-g++" >&2
        echo "  Install the ${target_arch} cross toolchain, then rerun this script." >&2
        exit 1
    fi
}

normalize_jobs() {
    local value="${1:-}"
    local name="${2:-jobs}"

    if [[ -z "$value" || ! "$value" =~ ^[0-9]+$ || "$value" -lt 1 ]]; then
        echo "${name} must be a positive integer (received: '${value}')." >&2
        exit 1
    fi

    printf '%s\n' "$value"
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --arch)           ARCH_REQUEST="$(normalize_arch "$2")"; shift ;;
        --jobs)           BUILD_JOBS="$(normalize_jobs "$2" "--jobs")"; shift ;;
        --lv2-jobs)       LV2_BUILD_JOBS="$(normalize_jobs "$2" "--lv2-jobs")"; shift ;;
        --skip-ts)        SKIP_TS=true ;;
        --skip-configure) SKIP_CONFIGURE=true ;;
        --skip-build)     SKIP_BUILD=true ;;
        --no-lv2)         BUILD_LV2=false ;;
        --no-rune)        BUILD_RUNE=false ;;
        --no-zip)         BUILD_ZIP=false ;;
        # The opt-in spellings from before LV2 and zip became the default; CI and the
        # README still pass them.
        --lv2)            BUILD_LV2=true ;;
        --zip)            BUILD_ZIP=true ;;
        --dist-dir)       DIST_DIR_OVERRIDE="$2"; shift ;;
        --build-dir)      BUILD_DIR_OVERRIDE="$2"; shift ;;
        --toolchain-file) TOOLCHAIN_FILE_OVERRIDE="$2"; shift ;;
        --help|-h)        print_usage; exit 0 ;;
        *) echo "Unknown option: $1" >&2; exit 1 ;;
    esac
    shift
done

HOST_ARCH="$(detect_host_arch)"

if [[ -z "$BUILD_JOBS" ]]; then
    if command -v nproc >/dev/null 2>&1; then
        BUILD_JOBS="$(nproc)"
    else
        BUILD_JOBS="1"
    fi
fi

BUILD_JOBS="$(normalize_jobs "$BUILD_JOBS" "build jobs")"
LV2_BUILD_JOBS="$(normalize_jobs "$LV2_BUILD_JOBS" "lv2 build jobs")"

choose_generator_args() {
    if [[ -n "${CMAKE_GENERATOR:-}" ]]; then
        printf '%s\n' "-G" "$CMAKE_GENERATOR"
    elif command -v ninja >/dev/null 2>&1; then
        printf '%s\n' "-G" "Ninja"
    fi
}

copy_artifact() {
    local src="$1"
    local dst_dir="$2"

    if [[ -e "$src" ]]; then
        cp -R "$src" "$dst_dir/"
        echo "  ✓ $(basename "$src") → ${dst_dir#"$SCRIPT_DIR/"}"
    else
        echo "  ⚠ Not found, skipping: ${src#"$SCRIPT_DIR/"}"
    fi
}

stage_clap_bundle() {
    local clap_src="$1"
    local clap_src_dir="$2"
    local clap_dst_root="$3"

    local bundle_dir="${clap_dst_root}/${CLAP_BUNDLE_DIR_NAME}"
    local bundle_binary_path="${bundle_dir}/${CLAP_BUNDLE_DIR_NAME}"

    if [[ -z "$clap_src" || ! -e "$clap_src" ]]; then
        echo "  ⚠ Not found, skipping CLAP bundle staging"
        return
    fi

    rm -rf "$bundle_dir"
    mkdir -p "$bundle_dir"

    if [[ -d "$clap_src" ]]; then
        cp -R "${clap_src}/." "$bundle_dir/"
    else
        cp "$clap_src" "$bundle_binary_path"
    fi

    # Keep UI/resources next to the CLAP binary so plugin runtime lookup works.
    if [[ -d "${clap_src_dir}/resources" ]]; then
        cp -R "${clap_src_dir}/resources" "$bundle_dir/"
    fi

    echo "  ✓ CLAP bundle → ${bundle_dir#"$SCRIPT_DIR/"}"
}

find_first_match() {
    local search_dir="$1"
    local pattern="$2"

    if [[ ! -d "$search_dir" ]]; then
        return 0
    fi

    find "$search_dir" -mindepth 1 -maxdepth 1 -name "$pattern" | sort | head -n 1
}

prune_ui_payload() {
    local ui_root="$1"

    if [[ ! -d "$ui_root" ]]; then
        return
    fi

    rm -rf \
        "$ui_root/node_modules" \
        "$ui_root/tests" \
        "$ui_root/Testing" \
        "$ui_root/ts" \
        "$ui_root/scripts" \
        "$ui_root/ui-components"

    rm -f \
        "$ui_root/package.json" \
        "$ui_root/package-lock.json" \
        "$ui_root/tsconfig.json" \
        "$ui_root/vitest.config.ts" \
        "$ui_root/index.template.html"
}

prune_staged_ui_payloads() {
    while IFS= read -r ui_root; do
        prune_ui_payload "$ui_root"
        echo "  ✓ Pruned non-runtime UI files → ${ui_root#"$SCRIPT_DIR/"}"
    done < <(find "$DIST_DIR" -type d -path "*/resources/ui" | sort)
}

rename_staged_linux_executable() {
    local app_dir="$1"
    local source_executable="$2"
    local destination_executable="$3"

    if [[ "$source_executable" == "$destination_executable" ]]; then
        return
    fi

    local source_path="${app_dir}/${source_executable}"
    local destination_path="${app_dir}/${destination_executable}"

    if [[ ! -f "$source_path" ]]; then
        echo "  ✗ Expected staged executable at ${source_path#"$SCRIPT_DIR/"}" >&2
        exit 1
    fi

    mv "$source_path" "$destination_path"
    echo "  ✓ Renamed standalone executable → ${destination_path#"$SCRIPT_DIR/"}"
}

check_linux_dependencies() {
    local target_arch="$1"
    local host_arch="$2"

    if ! command -v pkg-config >/dev/null 2>&1; then
        echo "" >&2
        echo "✗ pkg-config is required for Linux JUCE builds." >&2
        echo "  Install it first, then rerun this script." >&2
        exit 1
    fi

    # Cross-compiling: ask about the target's libraries, as the toolchain file does. Host ones
    # satisfy a plain pkg-config but give the cross compiler x86_64 (or arm64) headers.
    local pkg_config=(pkg-config)
    local compiler_prefix=""
    if [[ "$target_arch" != "$host_arch" ]]; then
        compiler_prefix="$(cross_compiler_prefix_for_arch "$target_arch")"
        if command -v "${compiler_prefix}-pkg-config" >/dev/null 2>&1; then
            pkg_config=("${compiler_prefix}-pkg-config")
        else
            local sysroot="${GUITARFX_LINUX_SYSROOT:-}"
            local libdir="${GUITARFX_LINUX_PKG_CONFIG_LIBDIR:-${PKG_CONFIG_LIBDIR:-}}"
            local pc_sysroot="${GUITARFX_LINUX_PKG_CONFIG_SYSROOT_DIR:-${PKG_CONFIG_SYSROOT_DIR:-}}"
            if [[ -z "$libdir" ]]; then
                libdir="${sysroot}/usr/lib/${compiler_prefix}/pkgconfig:${sysroot}/usr/share/pkgconfig"
                if [[ -n "$sysroot" ]]; then
                    libdir+=":${sysroot}/usr/lib/pkgconfig"
                    pc_sysroot="${pc_sysroot:-$sysroot}"
                fi
            fi
            pkg_config=(env -u PKG_CONFIG_PATH "PKG_CONFIG_LIBDIR=${libdir}" "PKG_CONFIG_SYSROOT_DIR=${pc_sysroot}" pkg-config)
        fi
    fi

    local missing_modules=()
    local required_modules=(
        alsa
        freetype2
        fontconfig
        gl
        libcurl
        x11
        xext
        xinerama
        xrandr
        xi
        gtk+-x11-3.0
        xcursor
    )

    local module
    for module in "${required_modules[@]}"; do
        if ! "${pkg_config[@]}" --exists "$module"; then
            missing_modules+=("$module")
        fi
    done

    if ! "${pkg_config[@]}" --exists webkit2gtk-4.1 && ! "${pkg_config[@]}" --exists webkit2gtk-4.0; then
        missing_modules+=("webkit2gtk-4.1/webkit2gtk-4.0")
    fi

    if (( ${#missing_modules[@]} > 0 )) && [[ "$target_arch" != "$host_arch" ]]; then
        local deb_arch="$target_arch"
        [[ "$deb_arch" == "x64" ]] && deb_arch="amd64"
        echo "" >&2
        echo "✗ Missing ${target_arch} Linux build dependencies: ${missing_modules[*]}" >&2
        echo "  The ${host_arch} packages do not count: the ${target_arch} build needs the ${target_arch} ones." >&2
        echo "  On Debian or Ubuntu, add the ${deb_arch} architecture and install them. Ubuntu serves arm64" >&2
        echo "  from ports.ubuntu.com, so add that source first (see BUILD.md, \"Cross-compiling for arm64\")." >&2
        echo "  sudo dpkg --add-architecture ${deb_arch} && sudo apt-get update" >&2
        echo "  sudo apt-get install crossbuild-essential-${deb_arch} libasound2-dev:${deb_arch} libx11-dev:${deb_arch} libxext-dev:${deb_arch} libxinerama-dev:${deb_arch} libxrandr-dev:${deb_arch} libxi-dev:${deb_arch} libxcursor-dev:${deb_arch} libfreetype-dev:${deb_arch} libfontconfig1-dev:${deb_arch} libcurl4-openssl-dev:${deb_arch} libgtk-3-dev:${deb_arch} libwebkit2gtk-4.1-dev:${deb_arch} libgl1-mesa-dev:${deb_arch} libegl-dev:${deb_arch} libglu1-mesa-dev:${deb_arch}" >&2
        echo "  Or point GUITARFX_LINUX_SYSROOT at a sysroot for ${target_arch} that has them." >&2
        exit 1
    fi

    if (( ${#missing_modules[@]} > 0 )); then
        echo "" >&2
        echo "✗ Missing Linux build dependencies: ${missing_modules[*]}" >&2
        echo "  Install the JUCE Linux packages, for example on Ubuntu:" >&2
        echo "  sudo apt-get update && sudo apt-get install build-essential pkg-config cmake ninja-build libasound2-dev libx11-dev libxext-dev libxinerama-dev libxrandr-dev libxi-dev libxcursor-dev libfreetype-dev libfontconfig1-dev libcurl4-openssl-dev libgtk-3-dev libwebkit2gtk-4.1-dev libgl1-mesa-dev libegl-dev libglu1-mesa-dev" >&2
        exit 1
    fi
}

if [[ ! -d "$JUCE_SUBMODULE_DIR" ]]; then
    echo "" >&2
    echo "✗ Missing JUCE submodule at ${JUCE_SUBMODULE_DIR#"$SCRIPT_DIR/"}" >&2
    echo "  Run: git -C juce submodule update --init --recursive" >&2
    echo "  If JUCE is still missing, clone it into juce/JUCE from the JUCE develop branch." >&2
    exit 1
fi

if [[ ! -d "$CLAP_EXTENSIONS_DIR" ]]; then
    echo "" >&2
    echo "✗ Missing clap-juce-extensions submodule at ${CLAP_EXTENSIONS_DIR#"$SCRIPT_DIR/"}" >&2
    echo "  Run: git -C juce submodule update --init --recursive" >&2
    exit 1
fi

build_for_arch() {
    local target_arch="$1"
    local build_dir="$2"
    local dist_dir="$3"
    local toolchain_file="$4"
    local artefacts_release="${build_dir}/SoundshedGuitar_artefacts/Release"
    local artefacts_fallback="${build_dir}/SoundshedGuitar_artefacts"
    local app_dst="${dist_dir}/opt/Soundshed/${LINUX_STANDALONE_DIR_NAME}"
    local vst3_dst="${dist_dir}/usr/lib/vst3"
    local clap_dst="${dist_dir}/usr/lib/clap"
    local lv2_dst="${dist_dir}/usr/lib/lv2"
    local rune_dir="${build_dir}/rune-ui"
    local rune_lib="libsoundshed_nano_rune_ui.so"

    echo "═══════════════════════════════════════════════════"
    echo "  Soundshed Guitar — Linux Distribution Build"
    echo "  Host arch: ${HOST_ARCH}"
    echo "  Target arch: ${target_arch}"
    echo "  Build dir: ${build_dir}"
    echo "  Dist dir: ${dist_dir}"
    echo "  LV2 plugin: ${BUILD_LV2}"
    echo "  Build jobs: ${BUILD_JOBS} (LV2: ${LV2_BUILD_JOBS})"
    if [[ -n "$toolchain_file" ]]; then
        echo "  Toolchain: ${toolchain_file#"$SCRIPT_DIR/"}"
    else
        echo "  Toolchain: native"
    fi
    [[ "$BUILD_ZIP" == true ]] && echo "  Zip archive: yes"
    echo "═══════════════════════════════════════════════════"

    check_linux_dependencies "$target_arch" "$HOST_ARCH"

    if [[ "$SKIP_TS" == false && "$UI_ALREADY_BUILT" == false ]]; then
        echo ""
        echo "▶ Building UI (TypeScript)…"
        (cd "$UI_DIR" && npm ci && npm run build)
        echo "  ✓ UI bundle built"
        UI_ALREADY_BUILT=true
    fi

    if [[ "$SKIP_CONFIGURE" == false ]]; then
        echo ""
        echo "▶ Configuring CMake for ${target_arch}…"
        mapfile -t generator_args < <(choose_generator_args)
        configure_args=(
            -Wno-dev
            -S "${SCRIPT_DIR}/juce"
            -B "$build_dir"
            "${generator_args[@]}"
            -DCMAKE_BUILD_TYPE=Release
            -DGUITARFX_ENABLE_LV2=$([[ "$BUILD_LV2" == true ]] && printf 'ON' || printf 'OFF')
            -DCMAKE_SUPPRESS_DEVELOPER_WARNINGS=ON
            # The app opens in the native UI, Rune. The older one, Nano Q, is for development
            # only: passed so a build tree that cached it ON drops it.
            -DSOUNDSHED_NANOQ_UI=OFF
            -DSOUNDSHED_RUNE_UI=ON
        )

        if [[ -n "$toolchain_file" ]]; then
            configure_args+=( -DCMAKE_TOOLCHAIN_FILE="$toolchain_file" )
        fi

        cmake "${configure_args[@]}"
        echo "  ✓ Configure complete"
    fi

    if [[ "$SKIP_BUILD" == false ]]; then
        # The native UI that the app and plugins load at run time (RuneUiEditor.cpp). It is
        # shipped when it is found, so without it an earlier one must go.
        echo ""
        rm -rf "$rune_dir"
        if [[ "$BUILD_RUNE" == true ]]; then
            echo "▶ Building the Rune UI (${target_arch}; a first build takes several minutes)…"
            if ! node "${SCRIPT_DIR}/tools/build-rune-ui.mjs" --platform "linux-${target_arch}" --out "$rune_dir"; then
                echo "  ✗ Rune UI build failed. Pass --no-rune to build without it." >&2
                exit 1
            fi
        else
            echo "▶ Leaving out the Rune UI (--no-rune)"
        fi

        echo ""
        echo "▶ Building Standalone (${target_arch})…"
        cmake --build "$build_dir" --target SoundshedGuitar_Standalone --parallel "$BUILD_JOBS"

        echo ""
        echo "▶ Building VST3 (${target_arch})…"
        cmake --build "$build_dir" --target SoundshedGuitar_VST3 --parallel "$BUILD_JOBS"

        echo ""
        echo "▶ Building CLAP (${target_arch})…"
        cmake --build "$build_dir" --target SoundshedGuitar_CLAP --parallel "$BUILD_JOBS"

        if [[ "$BUILD_LV2" == true ]]; then
            echo ""
            echo "▶ Building LV2 (${target_arch})…"
            cmake --build "$build_dir" --target SoundshedGuitar_LV2 --parallel "$LV2_BUILD_JOBS"
        fi

        echo ""
        echo "  ✓ All requested Linux targets built for ${target_arch}"
    fi

    echo ""
    echo "▶ Staging distribution layout for ${target_arch}…"

    local artefacts_dir="$artefacts_release"
    if [[ ! -d "$artefacts_dir" ]]; then
        artefacts_dir="$artefacts_fallback"
    fi

    local standalone_src_dir="${artefacts_dir}/Standalone"
    local vst3_src
    local clap_src
    local lv2_src

    vst3_src="$(find_first_match "${artefacts_dir}/VST3" "*.vst3")"
    clap_src="$(find_first_match "${artefacts_dir}/CLAP" "*.clap")"
    lv2_src="$(find_first_match "${artefacts_dir}/LV2" "*.lv2")"

    if [[ ! -d "$standalone_src_dir" ]]; then
        echo "  ✗ Standalone artifacts not found at ${standalone_src_dir#"$SCRIPT_DIR/"}" >&2
        echo "    Run without --skip-build first, or override --build-dir." >&2
        exit 1
    fi

    rm -rf "$dist_dir"
    mkdir -p "$app_dst" "$vst3_dst" "$clap_dst"

    if [[ "$BUILD_LV2" == true ]]; then
        mkdir -p "$lv2_dst"
    fi

    cp -R "${standalone_src_dir}/." "$app_dst/"
    echo "  ✓ Standalone payload → ${app_dst#"$SCRIPT_DIR/"}"
    rename_staged_linux_executable "$app_dst" "$PRODUCT" "$LINUX_STANDALONE_EXECUTABLE_NAME"

    # One copy beside the app, where the plugins look for it as well.
    if [[ "$BUILD_RUNE" == true && -f "${rune_dir}/${rune_lib}" ]]; then
        cp "${rune_dir}/${rune_lib}" "$app_dst/"
        echo "  ✓ Rune UI → ${app_dst#"$SCRIPT_DIR/"} ($(du -sh "${app_dst}/${rune_lib}" | cut -f1))"
    else
        echo "  ⚠ The Rune UI was not built, so it is left out."
    fi

    # What the app and its libraries are licensed under.
    mkdir -p "$app_dst/licenses"
    cp -R "${SCRIPT_DIR}/LICENSE" "${SCRIPT_DIR}/THIRD_PARTY_NOTICES.md" "${SCRIPT_DIR}/third-party-licenses" "$app_dst/licenses/"
    echo "  ✓ Licences → ${app_dst#"$SCRIPT_DIR/"}/licenses"

    copy_artifact "$vst3_src" "$vst3_dst"
    stage_clap_bundle "$clap_src" "${artefacts_dir}/CLAP" "$clap_dst"

    if [[ "$BUILD_LV2" == true ]]; then
        copy_artifact "$lv2_src" "$lv2_dst"
    fi

    DIST_DIR="$dist_dir"
    prune_staged_ui_payloads

    echo ""
    echo "═══════════════════════════════════════════════════"
    echo "  Distribution layout (${target_arch}):"
    find "$dist_dir" -mindepth 2 -maxdepth 8 \( -name "*.vst3" -o -name "*.clap" -o -name "*.lv2" -o -type f -name "$LINUX_STANDALONE_EXECUTABLE_NAME" \) \
        | sed "s|${SCRIPT_DIR}/||" | sort | sed 's/^/    /'
    echo "═══════════════════════════════════════════════════"

    if [[ "$BUILD_ZIP" == true ]]; then
        local zip_path="${SCRIPT_DIR}/SoundshedGuitar-${VERSION}-Linux-${target_arch}.zip"

        echo ""
        echo "▶ Creating zip archive for ${target_arch}…"
        rm -f "$zip_path"

        if command -v 7z >/dev/null 2>&1; then
            (cd "$dist_dir" && 7z a -tzip "$zip_path" .)
        elif command -v zip >/dev/null 2>&1; then
            (cd "$dist_dir" && zip -r "$zip_path" .)
        else
            echo "  ✗ Neither 7z nor zip is installed; cannot create archive." >&2
            exit 1
        fi

        echo "  ✓ Archive created: ${zip_path#"$SCRIPT_DIR/"}"
    fi
}

build_requested_arch() {
    local requested_arch="$1"
    local target_arch="$requested_arch"
    local build_dir
    local dist_dir
    local toolchain_file

    if [[ "$requested_arch" == "native" ]]; then
        target_arch="$HOST_ARCH"
    fi

    build_dir="$(resolve_arch_dir "$BUILD_DIR_OVERRIDE" "$(default_build_dir_for_arch "$target_arch")" "$target_arch" "$ARCH_REQUEST")"
    dist_dir="$(resolve_arch_dir "$DIST_DIR_OVERRIDE" "$(default_dist_dir_for_arch "$target_arch")" "$target_arch" "$ARCH_REQUEST")"
    toolchain_file="$(resolve_toolchain_file "$target_arch" "$HOST_ARCH")"

    if [[ "$target_arch" != "$HOST_ARCH" ]]; then
        ensure_cross_toolchain_ready "$target_arch" "$toolchain_file"
    fi

    build_for_arch "$target_arch" "$build_dir" "$dist_dir" "$toolchain_file"
}

if [[ "$ARCH_REQUEST" == "all" && -n "$TOOLCHAIN_FILE_OVERRIDE" ]]; then
    echo "--toolchain-file can only be used with a single target architecture." >&2
    exit 1
fi

if [[ "$ARCH_REQUEST" == "all" ]]; then
    build_requested_arch x64
    build_requested_arch arm64
else
    build_requested_arch "$ARCH_REQUEST"
fi

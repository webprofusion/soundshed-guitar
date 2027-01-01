#!/usr/bin/env bash
# build_macos.sh — Build Soundshed Guitar for macOS and stage a distribution folder.
#
# Usage: ./build_macos.sh [options]
#   --skip-ts       Skip the TypeScript/UI build step
#   --skip-build    Skip CMake build step (only re-stage artifacts)
#   --universal     Build universal binary (arm64 + x86_64) (default)
#   --native        Build only for the host architecture
#   --pkg           After staging, assemble a distributable macOS installer .pkg (default)
#   --no-pkg        Skip macOS installer .pkg assembly
#   --no-rune       Leave out the Rune UI (the default one), the one part that needs Rust
#                   (https://rustup.rs); the app then has the Standard UI only
#   --dist-dir <p>  Override the output staging directory (default: macos-dist)
#
# AAX (Pro Tools) is off: it is neither built nor packaged unless
# GUITARFX_ENABLE_AAX=1 is set in the environment. Retail Pro Tools loads it only
# once it is PACE-signed, which this script does not do: sign the built bundle with
# juce/packaging/sign-aax.sh, then package it with --skip-ts --skip-build --pkg, as
# .github/workflows/build-macos.yml does.
#
# --pkg asks wraptool (sign-aax.sh --verify-only) whether the staged AAX is signed,
# and leaves an AAX it cannot show to be signed out of the installer. As in
# build_windows.bat, two settings change that:
#   GUITARFX_REQUIRE_SIGNED_AAX=1  Fail instead of leaving the AAX out.
#   GUITARFX_ALLOW_UNSIGNED_AAX=1  Package an unsigned AAX (developer Pro Tools).
#
# GUITARFX_PKG_SIGN_ID, set to a Developer ID Installer identity (by name or hash, from
# security find-identity -v), has --pkg sign the installer with productsign.
# GUITARFX_CODESIGN_ID, a Developer ID Application identity, signs the staged app and
# plugins (not the AAX, which sign-aax.sh signs). GUITARFX_CODESIGN_KEYCHAIN optionally
# names the keychain holding it. GUITARFX_NOTARY_PROFILE, a notarytool keychain profile
# (xcrun notarytool store-credentials), has --pkg notarize and staple the signed installer.
#
# The app opens in the native UI, Rune. The older one, Nano Q, is for development only
# (SOUNDSHED_NANOQ_UI=OFF, passed so a build tree that cached it ON drops it).

# For macOS signing, using xcode > to get Developer ID Application cert, Developer ID INstaller cert
#   https://github.com/sudara/basic-macos-keychain-action/tree/v1/
#   https://melatonin.dev/blog/how-to-code-sign-and-notarize-macos-audio-plugins-in-ci/
#   DEV_ID_APP_CERT, the exported cert from Xcode which has then been base64-encoded.
#   DEV_ID_APP_PASSWORD, the password you supplied to Xcode at the time of cert export.
#   DEVELOPER_ID_APPLICATION, the name or the hashed id of the specific cert identity, as found via security find-identity -v.
#   To sign installers, you will need:
#   DEV_ID_INSTALLER_CERT
#   DEV_ID_INSTALLER_PASSWORD
#   DEVELOPER_ID_INSTALLER

set -euo pipefail

# ── Resolve workspace root (directory containing this script) ─────────────────
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR"

# ── Defaults ──────────────────────────────────────────────────────────────────
SKIP_TS=false
SKIP_BUILD=false
UNIVERSAL=true
BUILD_PKG=true
BUILD_RUNE=true
DIST_DIR="${SCRIPT_DIR}/macos-dist"
ENABLE_AAX=false
if [[ "${GUITARFX_ENABLE_AAX:-0}" == "1" ]]; then ENABLE_AAX=true; fi

normalize_arch() {
    case "$(printf '%s' "$1" | tr '[:upper:]' '[:lower:]')" in
        arm64|aarch64)
            printf '%s\n' "arm64"
            ;;
        x64|x86_64|amd64)
            printf '%s\n' "x86_64"
            ;;
        *)
            printf '%s\n' "$1"
            ;;
    esac
}

choose_generator_args() {
    if [[ -n "${CMAKE_GENERATOR:-}" ]]; then
        printf '%s\n' "-G" "$CMAKE_GENERATOR"
    elif command -v ninja >/dev/null 2>&1; then
        printf '%s\n' "-G" "Ninja"
    fi
}

HOST_ARCH="$(normalize_arch "$(uname -m)")"

while [[ $# -gt 0 ]]; do
    case "$1" in
        --skip-ts)    SKIP_TS=true ;;
        --skip-build) SKIP_BUILD=true ;;
        --universal)  UNIVERSAL=true ;;
        --native)     UNIVERSAL=false ;;
        --pkg)        BUILD_PKG=true ;;
        --no-pkg)     BUILD_PKG=false ;;
        --no-rune)    BUILD_RUNE=false ;;
        --dist-dir)   DIST_DIR="$2"; shift ;;
        *) echo "Unknown option: $1" >&2; exit 1 ;;
    esac
    shift
done

# Set here, not in the build step: the installer names them too, and --skip-build
# packages without that step.
if [[ "$UNIVERSAL" == true ]]; then
    TARGET_ARCHITECTURES="arm64;x86_64"
else
    TARGET_ARCHITECTURES="${HOST_ARCH}"
fi

# The oldest macOS the build and the installer accept; the same as the default in
# juce/CMakeLists.txt. Passed to CMake each time, since a build folder keeps the value
# it was first configured with.
MIN_MACOS="11.0"

# One build at a time in this checkout.
# shellcheck source=juce/packaging/macos-build-lock.sh
source "${SCRIPT_DIR}/juce/packaging/macos-build-lock.sh"
acquire_macos_build_lock "$SCRIPT_DIR"

# ── Paths ─────────────────────────────────────────────────────────────────────
JUCE_BUILDS="${SCRIPT_DIR}/juce/builds"
ARTEFACTS="${JUCE_BUILDS}/SoundshedGuitar_artefacts/Release"
UI_DIR="${SCRIPT_DIR}/core/ui"
RUNE_DIR="${JUCE_BUILDS}/rune-ui"
RUNE_LIB="libsoundshed_nano_rune_ui.dylib"

# macOS system destinations (relative inside DIST_DIR)
APP_DST="${DIST_DIR}/Applications"
VST3_DST="${DIST_DIR}/Library/Audio/Plug-Ins/VST3"
AU_DST="${DIST_DIR}/Library/Audio/Plug-Ins/Components"
CLAP_DST="${DIST_DIR}/Library/Audio/Plug-Ins/CLAP"
AAX_DST="${DIST_DIR}/Library/Application Support/Avid/Audio/Plug-Ins"

PRODUCT="Soundshed Guitar"

echo "═══════════════════════════════════════════════════"
echo "  Soundshed Guitar — macOS Distribution Build"
echo "  Dist dir: ${DIST_DIR}"
[[ "$UNIVERSAL" == true ]] && echo "  Architecture: universal (arm64 + x86_64)" || echo "  Architecture: native host (${HOST_ARCH})"
[[ "$BUILD_PKG"  == true ]] && echo "  Installer .pkg: yes"
[[ "$ENABLE_AAX" == true ]] && echo "  AAX: yes" || echo "  AAX: no (set GUITARFX_ENABLE_AAX=1 to build it)"
echo "═══════════════════════════════════════════════════"

# ── Step 1: TypeScript / UI bundle ────────────────────────────────────────────
if [[ "$SKIP_TS" == false ]]; then
    echo ""
    echo "▶ Building UI (TypeScript)…"
    (cd "$UI_DIR" && npm ci && npm run build)
    echo "  ✓ UI bundle built"
fi

# ── Step 2: CMake build ───────────────────────────────────────────────────────
if [[ "$SKIP_BUILD" == false ]]; then
    if [[ "$UNIVERSAL" == true ]]; then
        echo ""
        echo "▶ Configuring for universal binary (arm64 + x86_64)…"
    else
        echo ""
        echo "▶ Configuring for native host build (${HOST_ARCH})…"
    fi

    generator_args=()
    while IFS= read -r generator_arg; do
        generator_args+=("$generator_arg")
    done < <(choose_generator_args)

    cmake -B "$JUCE_BUILDS" -S "${SCRIPT_DIR}/juce" \
        "${generator_args[@]}" \
        -DCMAKE_BUILD_TYPE=Release \
        -DCMAKE_OSX_ARCHITECTURES="${TARGET_ARCHITECTURES}" \
        -DCMAKE_OSX_DEPLOYMENT_TARGET="${MIN_MACOS}" \
        -DGUITARFX_ENABLE_AAX="$([[ "$ENABLE_AAX" == true ]] && echo ON || echo OFF)" \
        -DSOUNDSHED_NANOQ_UI=OFF \
        -DSOUNDSHED_RUNE_UI=ON
    echo "  ✓ Configured"

    if [[ "$UNIVERSAL" == true ]]; then
        echo ""
        echo "  Architecture verification will run after staging."
    fi

    # The native UI that the app and plugins load at run time (RuneUiEditor.cpp). It is
    # shipped when it is found, so without it an earlier one must go.
    echo ""
    rm -rf "$RUNE_DIR"
    if [[ "$BUILD_RUNE" == true ]]; then
        echo "▶ Building the Rune UI (a first build takes several minutes)…"
        if [[ "$UNIVERSAL" == true ]]; then
            RUNE_PLATFORM="macos-universal"
        elif [[ "$HOST_ARCH" == "arm64" ]]; then
            RUNE_PLATFORM="macos-arm64"
        else
            RUNE_PLATFORM="macos-x64"
        fi
        if ! node "${SCRIPT_DIR}/tools/build-rune-ui.mjs" --platform "$RUNE_PLATFORM" --out "$RUNE_DIR"; then
            echo "  ✗ Rune UI build failed. Pass --no-rune to build without it." >&2
            exit 1
        fi
    else
        echo "▶ Leaving out the Rune UI (--no-rune)"
    fi

    echo ""
    echo "▶ Building Standalone…"
    cmake --build "$JUCE_BUILDS" --config Release --target SoundshedGuitar_Standalone --parallel

    echo ""
    echo "▶ Building AU…"
    cmake --build "$JUCE_BUILDS" --config Release --target SoundshedGuitar_AU --parallel

    echo ""
    echo "▶ Building VST3…"
    cmake --build "$JUCE_BUILDS" --config Release --target SoundshedGuitar_VST3 --parallel

    echo ""
    echo "▶ Building CLAP…"
    cmake --build "$JUCE_BUILDS" --config Release --target SoundshedGuitar_CLAP --parallel

    if [[ "$ENABLE_AAX" == true ]]; then
        echo ""
        echo "▶ Building AAX…"
        cmake --build "$JUCE_BUILDS" --config Release --target SoundshedGuitar_AAX --parallel
    fi

    echo ""
    echo "  ✓ All targets built"
fi

# ── Step 3: Stage distribution folder ────────────────────────────────────────
echo ""
echo "▶ Staging distribution layout…"

# Clean previous staging
rm -rf "$DIST_DIR"

mkdir -p "$APP_DST"
mkdir -p "$VST3_DST"
mkdir -p "$AU_DST"
mkdir -p "$CLAP_DST"
if [[ "$ENABLE_AAX" == true ]]; then mkdir -p "$AAX_DST"; fi

# Copy each artifact (use -R to handle .app / .vst3 / .component bundles)
SRC_APP="${ARTEFACTS}/Standalone/${PRODUCT}.app"
SRC_VST3="${ARTEFACTS}/VST3/${PRODUCT}.vst3"
SRC_AU="${ARTEFACTS}/AU/${PRODUCT}.component"
SRC_CLAP="${ARTEFACTS}/CLAP/${PRODUCT}.clap"
SRC_AAX="${ARTEFACTS}/AAX/${PRODUCT}.aaxplugin"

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

copy_artifact "$SRC_APP"  "$APP_DST"
copy_artifact "$SRC_VST3" "$VST3_DST"
copy_artifact "$SRC_AU"   "$AU_DST"
copy_artifact "$SRC_CLAP" "$CLAP_DST"
# A stale AAX from an earlier build may still sit in the artefacts folder;
# it is only staged when AAX is enabled.
if [[ "$ENABLE_AAX" == true ]]; then copy_artifact "$SRC_AAX" "$AAX_DST"; fi

bash "${SCRIPT_DIR}/juce/packaging/prune-ui.sh" "$DIST_DIR"

# ── Shared UI resources ─────────────────────────────────────────────────────
# Every format carries the same ui/ (about 40 MB), so the installer ships it once in
# /Library/Application Support/<product>/resources, where the app and plugins look
# after their own Resources (PluginProcessorAdapter::locateAssetsRoot), and the bundles
# go without. Before signing: removing files from a signed bundle breaks it. The AAX is
# signed before it is staged, so sign-aax.sh --strip-ui removes its copy; an AAX signed
# with its ui keeps it, which works but costs the space again.
SHARED_RES_DST="${DIST_DIR}/Library/Application Support/${PRODUCT}/resources"
SHARED_UI_SRC="${APP_DST}/${PRODUCT}.app/Contents/Resources/ui"
if [[ ! -f "${SHARED_UI_SRC}/index.html" ]]; then
    echo "  ✗ The staged app has no UI to share: ${SHARED_UI_SRC#"$SCRIPT_DIR/"}" >&2
    exit 1
fi
mkdir -p "$SHARED_RES_DST"
cp -R "$SHARED_UI_SRC" "$SHARED_RES_DST/"
rm -f "${SHARED_RES_DST}/ui/.soundshed-ui-stage"
for bundle in "${APP_DST}/${PRODUCT}.app" "${VST3_DST}/${PRODUCT}.vst3" \
              "${AU_DST}/${PRODUCT}.component" "${CLAP_DST}/${PRODUCT}.clap"; do
    rm -rf "${bundle}/Contents/Resources/ui"
done
echo "  ✓ UI shared once → ${SHARED_RES_DST#"$SCRIPT_DIR/"} ($(du -sh "${SHARED_RES_DST}/ui" | cut -f1))"
# What the app and its libraries are licensed under.
mkdir -p "${SHARED_RES_DST}/licenses"
cp -R "${SCRIPT_DIR}/LICENSE" "${SCRIPT_DIR}/THIRD_PARTY_NOTICES.md" "${SCRIPT_DIR}/third-party-licenses" "${SHARED_RES_DST}/licenses/"
echo "  ✓ Licences → ${SHARED_RES_DST#"$SCRIPT_DIR/"}/licenses"
# The Rune UI beside it, one copy for every format too. It is code, so it is signed below.
if [[ "$BUILD_RUNE" == true && -f "${RUNE_DIR}/${RUNE_LIB}" ]]; then
    cp "${RUNE_DIR}/${RUNE_LIB}" "$SHARED_RES_DST/"
    echo "  ✓ Rune UI → ${SHARED_RES_DST#"$SCRIPT_DIR/"} ($(du -sh "${SHARED_RES_DST}/${RUNE_LIB}" | cut -f1))"
else
    echo "  ⚠ The Rune UI was not built, so it is left out."
fi
# Only when packaging: a build-only run stages the AAX before it is signed.
if [[ "$BUILD_PKG" == true && "$ENABLE_AAX" == true && -d "${AAX_DST}/${PRODUCT}.aaxplugin/Contents/Resources/ui" ]]; then
    echo "  ⚠ The AAX carries its own UI: sign it with sign-aax.sh --strip-ui to use the shared copy."
fi

require_staged_artifact() {
    local path="$1"
    local label="$2"

    if [[ ! -e "$path" ]]; then
        echo "  ✗ Missing staged ${label}: ${path#"$SCRIPT_DIR/"}" >&2
        echo "    Ensure the corresponding target was built successfully before packaging." >&2
        exit 1
    fi
}

require_staged_artifact "${APP_DST}/${PRODUCT}.app" "Standalone bundle"
require_staged_artifact "${VST3_DST}/${PRODUCT}.vst3" "VST3 bundle"
require_staged_artifact "${CLAP_DST}/${PRODUCT}.clap" "CLAP bundle"
if [[ "$ENABLE_AAX" == true ]]; then
    require_staged_artifact "${AAX_DST}/${PRODUCT}.aaxplugin" "AAX bundle"
fi

# ── Developer ID signing of the staged bundles ──────────────────────────────
# With GUITARFX_CODESIGN_ID set, sign the staged app and plugins as the Build macOS
# workflow does, after the prune above. The AAX is left alone: sign-aax.sh signs it
# with wraptool, and another codesign would break its PACE signature.
if [[ -n "${GUITARFX_CODESIGN_ID:-}" ]]; then
    echo ""
    echo "▶ Signing staged bundles (Developer ID)…"
    codesign_bundle() {
        local path="$1"
        local entitlements="${2:-}"
        local args=(--force --sign "$GUITARFX_CODESIGN_ID" --deep --strict --options runtime --timestamp)
        if [[ -n "$entitlements" ]]; then args+=(--entitlements "$entitlements"); fi
        if [[ -n "${GUITARFX_CODESIGN_KEYCHAIN:-}" ]]; then args+=(--keychain "$GUITARFX_CODESIGN_KEYCHAIN"); fi
        if ! codesign "${args[@]}" "$path" || ! codesign --verify --strict "$path"; then
            echo "  ✗ Signing failed: ${path#"$SCRIPT_DIR/"}" >&2
            echo "    Check GUITARFX_CODESIGN_ID against security find-identity -v -p codesigning." >&2
            exit 1
        fi
        echo "  ✓ Signed: $(basename "$path")"
    }
    codesign_bundle "${APP_DST}/${PRODUCT}.app" "${SCRIPT_DIR}/core/macos.standalone.entitlements"
    codesign_bundle "${VST3_DST}/${PRODUCT}.vst3"
    if [[ -e "${AU_DST}/${PRODUCT}.component" ]]; then codesign_bundle "${AU_DST}/${PRODUCT}.component"; fi
    codesign_bundle "${CLAP_DST}/${PRODUCT}.clap"
    if [[ -e "${SHARED_RES_DST}/${RUNE_LIB}" ]]; then codesign_bundle "${SHARED_RES_DST}/${RUNE_LIB}"; fi
fi

echo ""
echo "═══════════════════════════════════════════════════"
echo "  Distribution layout:"
find "$DIST_DIR" -mindepth 2 -maxdepth 8 \( -name "*.app" -o -name "*.vst3" -o -name "*.component" -o -name "*.clap" -o -name "*.aaxplugin" \) \
    | sed "s|${SCRIPT_DIR}/||" | sort | sed 's/^/    /'

# When a universal build was requested, confirm each main binary contains both slices.
if [[ "$UNIVERSAL" == true ]]; then
    echo ""
    echo "  Architecture verification (lipo):"
    while IFS= read -r bundle; do
        # Find the main executable inside the bundle (deepest Mach-O)
        exe=$(find "$bundle" -type f -perm +0111 | head -1)
        if [[ -n "$exe" ]]; then
            archs=$(lipo -archs "$exe" 2>/dev/null || echo "unknown")
            printf "    %-45s  %s\n" "$(basename "$bundle")" "$archs"
        fi
    done < <(find "$DIST_DIR" -mindepth 3 -maxdepth 8 \( -name "*.app" -o -name "*.vst3" -o -name "*.component" -o -name "*.clap" -o -name "*.aaxplugin" \))
fi

echo "═══════════════════════════════════════════════════"

# ── Step 4: Build installer .pkg ─────────────────────────────────────────────
if [[ "$BUILD_PKG" == true ]]; then
    VERSION="$(cat "${SCRIPT_DIR}/juce/VERSION" 2>/dev/null || echo "1.0.0")"
    PKG_STAGING="${DIST_DIR}/pkg-staging"
    COMPONENTS_DIR="${PKG_STAGING}/components"
    PKG_OUT="${DIST_DIR}/SoundshedGuitar-${VERSION}.pkg"

    echo ""
    echo "▶ Building installer package (v${VERSION})…"

    # Verify staging is complete before proceeding
    if [[ ! -e "${APP_DST}/${PRODUCT}.app" ]] && \
       [[ ! -e "${VST3_DST}/${PRODUCT}.vst3" ]]; then
        echo "  ✗ No staged artifacts found in ${DIST_DIR#"$SCRIPT_DIR/"}." >&2
        echo "    Run without --skip-build first, or without --pkg if build is missing." >&2
        exit 1
    fi

    # ── Decide whether the installer carries the AAX ─────────────────────────
    # Retail Pro Tools rejects an AAX that is not PACE-signed, so the installer
    # carries it only once wraptool says the staged bundle is signed. The settings
    # are described at the top of this script.
    INCLUDE_AAX=false
    if [[ "$ENABLE_AAX" == true ]]; then
        STAGED_AAX="${AAX_DST}/${PRODUCT}.aaxplugin"
        echo ""
        echo "  Checking the AAX's PACE signature…"
        aax_verify_status=0
        bash "${SCRIPT_DIR}/juce/packaging/sign-aax.sh" --verify-only "$STAGED_AAX" || aax_verify_status=$?
        case "$aax_verify_status" in
            0) AAX_STATUS="signed" ;;
            1) AAX_STATUS="unsigned" ;;
            *) AAX_STATUS="of unknown signature, as the check failed" ;;
        esac

        if [[ "$AAX_STATUS" == "signed" ]]; then
            INCLUDE_AAX=true
        elif [[ "$AAX_STATUS" == "unsigned" && "${GUITARFX_ALLOW_UNSIGNED_AAX:-0}" == "1" ]]; then
            INCLUDE_AAX=true
            echo "  ⚠ Packaging an unsigned AAX (GUITARFX_ALLOW_UNSIGNED_AAX=1); retail Pro Tools will reject it."
        elif [[ "${GUITARFX_REQUIRE_SIGNED_AAX:-0}" == "1" ]]; then
            echo "  ✗ GUITARFX_REQUIRE_SIGNED_AAX=1 but the AAX is ${AAX_STATUS}: ${STAGED_AAX#"$SCRIPT_DIR/"}" >&2
            exit 1
        else
            echo "  ⚠ Leaving the AAX out of the installer; it is ${AAX_STATUS}."
            echo "    Sign it with juce/packaging/sign-aax.sh, then run again with --skip-ts --skip-build --pkg."
        fi
        echo "  AAX: ${AAX_STATUS}, included=${INCLUDE_AAX}"
    fi

    rm -rf "$PKG_STAGING"
    mkdir -p "$COMPONENTS_DIR"

    # Payload roots — each mirrors the filesystem layout from / so pkgbuild can
    # install each bundle to its correct system destination.
    ROOT_STANDALONE="${PKG_STAGING}/root-standalone"
    ROOT_VST3="${PKG_STAGING}/root-vst3"
    ROOT_AU="${PKG_STAGING}/root-au"
    ROOT_CLAP="${PKG_STAGING}/root-clap"
    ROOT_AAX="${PKG_STAGING}/root-aax"
    ROOT_RESOURCES="${PKG_STAGING}/root-resources"

    mkdir -p "${ROOT_STANDALONE}/Applications"
    mkdir -p "${ROOT_VST3}/Library/Audio/Plug-Ins/VST3"
    mkdir -p "${ROOT_AU}/Library/Audio/Plug-Ins/Components"
    mkdir -p "${ROOT_CLAP}/Library/Audio/Plug-Ins/CLAP"
    mkdir -p "${ROOT_RESOURCES}/Library/Application Support/${PRODUCT}"
    if [[ "$INCLUDE_AAX" == true ]]; then mkdir -p "${ROOT_AAX}/Library/Application Support/Avid/Audio/Plug-Ins"; fi


    # Copy a pre-signed bundle into a pkg root without mutating its contents.
    # Any modification after signing invalidates notarization.
    stage_bundle() {
        local src="$1"
        local dst_dir="$2"
        if [[ -e "$src" ]]; then
            cp -R "$src" "${dst_dir}/"
            echo "  ✓ Staged: $(basename "$src")"
        else
            echo "  ⚠ Skipping (not found): $(basename "$src")"
        fi
    }

    if [[ ! -f "${SHARED_RES_DST}/ui/index.html" ]]; then
        echo "  ✗ No shared UI staged: ${SHARED_RES_DST#"$SCRIPT_DIR/"}" >&2
        exit 1
    fi
    cp -R "$SHARED_RES_DST" "${ROOT_RESOURCES}/Library/Application Support/${PRODUCT}/"
    echo "  ✓ Staged: shared resources"
    stage_bundle "${APP_DST}/${PRODUCT}.app"      "${ROOT_STANDALONE}/Applications"
    stage_bundle "${VST3_DST}/${PRODUCT}.vst3"    "${ROOT_VST3}/Library/Audio/Plug-Ins/VST3"
    stage_bundle "${AU_DST}/${PRODUCT}.component" "${ROOT_AU}/Library/Audio/Plug-Ins/Components"
    stage_bundle "${CLAP_DST}/${PRODUCT}.clap"    "${ROOT_CLAP}/Library/Audio/Plug-Ins/CLAP"
    if [[ "$INCLUDE_AAX" == true ]]; then
        stage_bundle "${AAX_DST}/${PRODUCT}.aaxplugin" "${ROOT_AAX}/Library/Application Support/Avid/Audio/Plug-Ins"
    fi

    # ── Component packages ────────────────────────────────────────────────────
    echo ""
    echo "  Building component packages…"

    # Force BundleIsRelocatable off so the installer always places the app at
    # /Applications rather than reusing/relocating a copy found elsewhere on
    # disk (which can silently leave old, unsigned/unnotarized builds in
    # place).
    STANDALONE_COMPONENT_PLIST="${PKG_STAGING}/standalone-component.plist"
    pkgbuild \
        --analyze \
        --root "$ROOT_STANDALONE" \
        "$STANDALONE_COMPONENT_PLIST"
    plutil -replace BundleIsRelocatable -bool NO "$STANDALONE_COMPONENT_PLIST"

    pkgbuild \
        --root "$ROOT_STANDALONE" \
        --component-plist "$STANDALONE_COMPONENT_PLIST" \
        --identifier "com.soundshed.guitar.standalone" \
        --version "$VERSION" \
        --install-location "/" \
        "${COMPONENTS_DIR}/standalone.pkg"
    echo "  ✓ standalone.pkg"

    # The shared UI, installed with any format. Its preinstall, which so runs on every
    # install, clears what earlier versions left: the old shared UI, and copies of the
    # plugins in the user's own folders (juce/packaging/macos-preinstall.sh).
    RESOURCES_SCRIPTS="${PKG_STAGING}/resources-scripts"
    mkdir -p "$RESOURCES_SCRIPTS"
    cp "${SCRIPT_DIR}/juce/packaging/macos-preinstall.sh" "${RESOURCES_SCRIPTS}/preinstall"
    chmod +x "${RESOURCES_SCRIPTS}/preinstall"
    pkgbuild \
        --root "$ROOT_RESOURCES" \
        --scripts "$RESOURCES_SCRIPTS" \
        --identifier "com.soundshed.guitar.resources" \
        --version "$VERSION" \
        --install-location "/" \
        "${COMPONENTS_DIR}/resources.pkg"
    echo "  ✓ resources.pkg"

    pkgbuild \
        --root "$ROOT_VST3" \
        --identifier "com.soundshed.guitar.vst3" \
        --version "$VERSION" \
        --install-location "/" \
        "${COMPONENTS_DIR}/vst3.pkg"
    echo "  ✓ vst3.pkg"

    pkgbuild \
        --root "$ROOT_AU" \
        --identifier "com.soundshed.guitar.au" \
        --version "$VERSION" \
        --install-location "/" \
        "${COMPONENTS_DIR}/au.pkg"
    echo "  ✓ au.pkg"

    pkgbuild \
        --root "$ROOT_CLAP" \
        --identifier "com.soundshed.guitar.clap" \
        --version "$VERSION" \
        --install-location "/" \
        "${COMPONENTS_DIR}/clap.pkg"
    echo "  ✓ clap.pkg"

    AAX_OUTLINE=""
    AAX_CHOICE=""
    AAX_PKG_REF=""
    if [[ "$INCLUDE_AAX" == true ]]; then
        pkgbuild \
            --root "$ROOT_AAX" \
            --identifier "com.soundshed.guitar.aax" \
            --version "$VERSION" \
            --install-location "/" \
            "${COMPONENTS_DIR}/aax.pkg"
        echo "  ✓ aax.pkg"
        AAX_OUTLINE='<line choice="choice-aax"/>'
        AAX_CHOICE='<choice id="choice-aax" title="AAX Plugin"
            description="AAX plugin for Avid Pro Tools."
            start_selected="true">
        <pkg-ref id="com.soundshed.guitar.aax"/>
    </choice>'
        AAX_PKG_REF='<pkg-ref id="com.soundshed.guitar.aax">#aax.pkg</pkg-ref>'
    fi

    # Without hostArchitectures, Installer asks for Rosetta on an Apple Silicon Mac.
    PKG_HOST_ARCHITECTURES="${TARGET_ARCHITECTURES//;/,}"

    # ── Distribution XML ──────────────────────────────────────────────────────
    DIST_XML="${PKG_STAGING}/distribution.xml"
    cat > "$DIST_XML" <<DISTXML
<?xml version="1.0" encoding="utf-8"?>
<installer-gui-script minSpecVersion="2">
    <title>Soundshed Guitar ${VERSION}</title>
    <organization>com.soundshed</organization>
    <domains enable_localSystem="true"/>
    <options customize="always" require-scripts="true" rootVolumeOnly="true" hostArchitectures="${PKG_HOST_ARCHITECTURES}"/>
    <!-- The same minimum as the build. -->
    <allowed-os-versions>
        <os-version min="${MIN_MACOS}"/>
    </allowed-os-versions>

    <choices-outline>
        <line choice="choice-resources"/>
        <line choice="choice-standalone"/>
        <line choice="choice-vst3"/>
        <line choice="choice-au"/>
        <line choice="choice-clap"/>
        ${AAX_OUTLINE}
    </choices-outline>

    <!-- Optional formats: user can deselect any of these. Use start_selected,
         not selected: Installer re-evaluates selected on every click, so
         selected="true" re-ticks each earlier choice and only one can stay
         deselected. -->
    <!-- The UI every format shares. Hidden and always installed. -->
    <choice id="choice-resources" title="Shared Resources"
            description="Interface and factory content used by the app and every plugin."
            visible="false" enabled="false" start_selected="true">
        <pkg-ref id="com.soundshed.guitar.resources"/>
    </choice>
    <choice id="choice-standalone" title="Standalone App"
            description="Soundshed Guitar standalone application."
            start_selected="true">
        <pkg-ref id="com.soundshed.guitar.standalone"/>
    </choice>
    <choice id="choice-vst3" title="VST3 Plugin"
            description="VST3 plugin for use in a DAW."
            start_selected="true">
        <pkg-ref id="com.soundshed.guitar.vst3"/>
    </choice>
    <choice id="choice-au" title="Audio Unit (AU) Plugin"
            description="Audio Unit plugin for Logic Pro and other AU hosts."
            start_selected="true">
        <pkg-ref id="com.soundshed.guitar.au"/>
    </choice>
    <choice id="choice-clap" title="CLAP Plugin"
            description="CLAP plugin for CLAP-compatible DAWs."
            start_selected="true">
        <pkg-ref id="com.soundshed.guitar.clap"/>
    </choice>
    ${AAX_CHOICE}

    <pkg-ref id="com.soundshed.guitar.resources">#resources.pkg</pkg-ref>
    <pkg-ref id="com.soundshed.guitar.standalone">#standalone.pkg</pkg-ref>
    <pkg-ref id="com.soundshed.guitar.vst3">#vst3.pkg</pkg-ref>
    <pkg-ref id="com.soundshed.guitar.au">#au.pkg</pkg-ref>
    <pkg-ref id="com.soundshed.guitar.clap">#clap.pkg</pkg-ref>
    ${AAX_PKG_REF}
</installer-gui-script>
DISTXML

    # ── Assemble final distribution package ──────────────────────────────────
    echo ""
    echo "  Assembling distribution package…"
    productbuild \
        --distribution "$DIST_XML" \
        --package-path "$COMPONENTS_DIR" \
        "$PKG_OUT"

    # Sign the installer in place when an installer identity is given.
    if [[ -n "${GUITARFX_PKG_SIGN_ID:-}" ]]; then
        echo ""
        echo "  Signing the installer (productsign)…"
        UNSIGNED_PKG="${PKG_STAGING}/unsigned.pkg"
        mv "$PKG_OUT" "$UNSIGNED_PKG"
        if ! productsign --sign "$GUITARFX_PKG_SIGN_ID" --timestamp "$UNSIGNED_PKG" "$PKG_OUT"; then
            echo "  ✗ productsign failed. Check GUITARFX_PKG_SIGN_ID against security find-identity -v (a Developer ID Installer identity), and that its keychain is unlocked." >&2
            exit 1
        fi
        rm -f "$UNSIGNED_PKG"
        pkgutil --check-signature "$PKG_OUT" | sed 's/^/    /'
    fi

    # Notarize and staple when a notarytool keychain profile is given.
    if [[ -n "${GUITARFX_NOTARY_PROFILE:-}" ]]; then
        if [[ -z "${GUITARFX_PKG_SIGN_ID:-}" ]]; then
            echo "  ✗ GUITARFX_NOTARY_PROFILE is set but GUITARFX_PKG_SIGN_ID is not: only a signed installer can be notarized." >&2
            exit 1
        fi
        echo ""
        echo "  Notarizing the installer (notarytool, profile ${GUITARFX_NOTARY_PROFILE}); this can take several minutes…"
        # Outside the dist folder, which another build run would wipe mid-submission.
        NOTARY_JSON="$(mktemp -t soundshed-notary)"
        notary_exit=0
        xcrun notarytool submit "$PKG_OUT" --keychain-profile "$GUITARFX_NOTARY_PROFILE" \
            --wait --output-format json > "$NOTARY_JSON" || notary_exit=$?
        # plutil prints its errors to stdout, so a failed read must not be kept.
        NOTARY_ID="$(plutil -extract id raw -o - "$NOTARY_JSON" 2>/dev/null)" || NOTARY_ID=""
        NOTARY_STATUS="$(plutil -extract status raw -o - "$NOTARY_JSON" 2>/dev/null)" || NOTARY_STATUS=""
        echo "    Submission: ${NOTARY_ID:-unknown}, status: ${NOTARY_STATUS:-unknown}"
        if [[ "$NOTARY_STATUS" != "Accepted" ]]; then
            cat "$NOTARY_JSON" >&2 || true
            if [[ -n "$NOTARY_ID" ]]; then
                echo "  Notary log:" >&2
                xcrun notarytool log "$NOTARY_ID" --keychain-profile "$GUITARFX_NOTARY_PROFILE" >&2 || true
            fi
            rm -f "$NOTARY_JSON"
            echo "  ✗ Notarization failed (notarytool exit ${notary_exit}, status ${NOTARY_STATUS:-unknown})." >&2
            echo "    Check the profile with: xcrun notarytool history --keychain-profile \"${GUITARFX_NOTARY_PROFILE}\"" >&2
            echo "    Create it with: xcrun notarytool store-credentials \"${GUITARFX_NOTARY_PROFILE}\" --apple-id <id> --team-id <team>" >&2
            exit 1
        fi
        rm -f "$NOTARY_JSON"
        xcrun stapler staple "$PKG_OUT"
        spctl --assess --type install -vv "$PKG_OUT" 2>&1 | sed 's/^/    /'
    fi

    echo ""
    echo "  ✓ Installer: ${PKG_OUT#"$SCRIPT_DIR/"}"
    echo "    Size: $(du -sh "$PKG_OUT" | cut -f1)"
    echo "═══════════════════════════════════════════════════"
fi

echo "  Done."

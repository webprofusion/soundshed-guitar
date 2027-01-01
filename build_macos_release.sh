#!/usr/bin/env bash
# build_macos_release.sh — Fully refresh the macOS release build in one go: build the
# UI and every format, PACE-sign the AAX, Developer ID-sign the app and plugins, then
# build, sign, notarize and staple the installer in macos-dist/.
#
# Usage: ./build_macos_release.sh [options]
#   --settings <file>  Settings to source first (default: ./set_aax.sh when it exists)
#   --clean            Remove the built bundles and macos-dist first, so nothing left
#                      over from an earlier build is packaged (compiled objects are kept)
#   --native           Build only for the host architecture (default: universal)
#   --no-notarize      Sign but do not notarize the installer
#   --no-rune          Leave out the Rune UI, the one part that needs Rust (https://rustup.rs)
#
# The settings are the environment variables build_macos.sh and
# juce/packaging/sign-aax.sh read; set_aax.sh holds them for this machine:
#   GUITARFX_ENABLE_AAX=1                  build, sign and package the AAX
#   GUITARFX_AAX_WRAP_GUID, or GUITARFX_AAX_CUSTOMER_NUMBER + GUITARFX_AAX_CUSTOMER_NAME
#   GUITARFX_AAX_SIGN_ID                   Developer ID Application identity (AAX)
#   GUITARFX_CODESIGN_ID                   Developer ID Application identity (app, plugins)
#   GUITARFX_PKG_SIGN_ID                   Developer ID Installer identity
#   GUITARFX_NOTARY_PROFILE                notarytool keychain profile
# Each one is checked before the build starts, so a missing certificate or profile
# fails in seconds rather than after the build.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR"

SETTINGS=""
CLEAN=false
ARCH_FLAG="--universal"
NOTARIZE=true
RUNE_ARGS=()

while [[ $# -gt 0 ]]; do
    case "$1" in
        --settings)    SETTINGS="${2:-}"; shift ;;
        --clean)       CLEAN=true ;;
        --native)      ARCH_FLAG="--native" ;;
        --universal)   ARCH_FLAG="--universal" ;;
        --no-notarize) NOTARIZE=false ;;
        --no-rune)     RUNE_ARGS=(--no-rune) ;;
        -h|--help)     sed -n '2,/^$/p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 0 ;;
        *) echo "ERROR: Unknown option: $1" >&2; exit 1 ;;
    esac
    shift
done

fail() {
    echo "  ✗ $*" >&2
    exit 1
}

# ── Settings ──────────────────────────────────────────────────────────────────
if [[ -z "$SETTINGS" && -f "${SCRIPT_DIR}/set_aax.sh" ]]; then
    SETTINGS="${SCRIPT_DIR}/set_aax.sh"
fi
if [[ -n "$SETTINGS" ]]; then
    [[ -f "$SETTINGS" ]] || fail "Settings file not found: $SETTINGS"
    # shellcheck source=/dev/null
    source "$SETTINGS"
fi
if [[ "$NOTARIZE" == false ]]; then
    unset GUITARFX_NOTARY_PROFILE
fi

AAX_ENABLED=false
if [[ "${GUITARFX_ENABLE_AAX:-0}" == "1" ]]; then AAX_ENABLED=true; fi

AAX_BUNDLE="${SCRIPT_DIR}/juce/builds/SoundshedGuitar_artefacts/Release/AAX/Soundshed Guitar.aaxplugin"
STARTED=$SECONDS

echo "═══════════════════════════════════════════════════"
echo "  Soundshed Guitar — macOS release refresh"
echo "  Settings: ${SETTINGS:-environment only}"
echo "  Clean: ${CLEAN}   Architecture: ${ARCH_FLAG#--}   AAX: ${AAX_ENABLED}"
echo "═══════════════════════════════════════════════════"

# ── Preflight ─────────────────────────────────────────────────────────────────
echo ""
echo "▶ Checking signing setup…"

has_identity() {
    # $1: identity name or hash; $2: security find-identity policy options
    local identity="$1"
    shift
    security find-identity -v "$@" 2>/dev/null | grep -F -q -- "$identity"
}

if [[ -n "${GUITARFX_CODESIGN_ID:-}" ]]; then
    has_identity "$GUITARFX_CODESIGN_ID" -p codesigning \
        || fail "GUITARFX_CODESIGN_ID is not a valid code signing identity in your keychains."
    echo "  ✓ App and plugin signing identity"
else
    echo "  ⚠ GUITARFX_CODESIGN_ID is not set: the app and plugins stay ad-hoc signed."
fi

if [[ "$AAX_ENABLED" == true ]]; then
    [[ -n "${GUITARFX_AAX_SIGN_ID:-}" ]] || fail "GUITARFX_AAX_SIGN_ID is not set; it is needed to sign the AAX."
    has_identity "$GUITARFX_AAX_SIGN_ID" -p codesigning \
        || fail "GUITARFX_AAX_SIGN_ID is not a valid code signing identity in your keychains."
    [[ -n "${GUITARFX_AAX_WRAP_GUID:-}" || ( -n "${GUITARFX_AAX_CUSTOMER_NUMBER:-}" && -n "${GUITARFX_AAX_CUSTOMER_NAME:-}" ) ]] \
        || fail "No PACE identity: set GUITARFX_AAX_WRAP_GUID, or GUITARFX_AAX_CUSTOMER_NUMBER with GUITARFX_AAX_CUSTOMER_NAME."
    if [[ -z "${GUITARFX_WRAPTOOL:-}" ]] && ! command -v wraptool >/dev/null 2>&1 \
        && ! compgen -G "/Applications/PACEAntiPiracy/Eden/Fusion/*/bin/wraptool" >/dev/null \
        && ! compgen -G "/Applications/PACEAntiPiracy/Eden/Fusion/Versions/*/bin/wraptool" >/dev/null; then
        fail "wraptool not found. Install the PACE AAX code signing tools, or set GUITARFX_WRAPTOOL."
    fi
    echo "  ✓ AAX signing (wraptool, PACE identity, signing identity)"
    if ! system_profiler SPUSBDataType 2>/dev/null | grep -q -i "ilok"; then
        echo "  ⚠ No iLok found on USB; wraptool will fail unless it can sign another way."
    fi
fi

if [[ -n "${GUITARFX_PKG_SIGN_ID:-}" ]]; then
    has_identity "$GUITARFX_PKG_SIGN_ID" \
        || fail "GUITARFX_PKG_SIGN_ID is not a valid identity in your keychains."
    echo "  ✓ Installer signing identity"
else
    echo "  ⚠ GUITARFX_PKG_SIGN_ID is not set: the installer stays unsigned."
fi

if [[ -n "${GUITARFX_NOTARY_PROFILE:-}" ]]; then
    [[ -n "${GUITARFX_PKG_SIGN_ID:-}" ]] || fail "Notarizing needs a signed installer: set GUITARFX_PKG_SIGN_ID, or pass --no-notarize."
    xcrun notarytool history --keychain-profile "$GUITARFX_NOTARY_PROFILE" >/dev/null 2>&1 \
        || fail "The notarytool profile \"${GUITARFX_NOTARY_PROFILE}\" does not work. Create it with: xcrun notarytool store-credentials \"${GUITARFX_NOTARY_PROFILE}\" --apple-id <id> --team-id <team>"
    echo "  ✓ Notarization profile \"${GUITARFX_NOTARY_PROFILE}\""
else
    echo "  ⚠ No notarization: the installer will not pass Gatekeeper on other Macs."
fi

# Held until this script ends; build_macos.sh, run below, sees it is ours.
# shellcheck source=juce/packaging/macos-build-lock.sh
source "${SCRIPT_DIR}/juce/packaging/macos-build-lock.sh"
acquire_macos_build_lock "$SCRIPT_DIR"

# ── Clean ─────────────────────────────────────────────────────────────────────
if [[ "$CLEAN" == true ]]; then
    echo ""
    echo "▶ Removing built bundles and macos-dist…"
    rm -rf "${SCRIPT_DIR}/juce/builds/SoundshedGuitar_artefacts" "${SCRIPT_DIR}/macos-dist"
fi

# ── Build ─────────────────────────────────────────────────────────────────────
echo ""
echo "▶ Building (UI and every format)…"
# The + form because macOS's bash 3.2 calls an empty array unset.
"${SCRIPT_DIR}/build_macos.sh" "$ARCH_FLAG" --no-pkg ${RUNE_ARGS[@]+"${RUNE_ARGS[@]}"}

# ── Sign the AAX ──────────────────────────────────────────────────────────────
# After the build and before packaging: the package step copies the bundle as it is.
if [[ "$AAX_ENABLED" == true ]]; then
    echo ""
    echo "▶ Signing the AAX (PACE wraptool)…"
    # --strip-ui: the installer ships the UI once, shared by every format.
    bash "${SCRIPT_DIR}/juce/packaging/sign-aax.sh" --strip-ui "$AAX_BUNDLE"
    # A release must not quietly ship without the AAX.
    export GUITARFX_REQUIRE_SIGNED_AAX=1
fi

# ── Package ───────────────────────────────────────────────────────────────────
echo ""
echo "▶ Packaging (stage, sign, installer, notarize)…"
"${SCRIPT_DIR}/build_macos.sh" "$ARCH_FLAG" --skip-ts --skip-build --pkg

# ── Summary ───────────────────────────────────────────────────────────────────
VERSION="$(cat "${SCRIPT_DIR}/juce/VERSION" 2>/dev/null || echo "1.0.0")"
PKG="${SCRIPT_DIR}/macos-dist/SoundshedGuitar-${VERSION}.pkg"
[[ -f "$PKG" ]] || fail "The installer was not built: $PKG"

elapsed=$((SECONDS - STARTED))
echo ""
echo "═══════════════════════════════════════════════════"
echo "  Installer: ${PKG#"$SCRIPT_DIR/"} ($(du -sh "$PKG" | cut -f1))"
echo "  Signature: $(pkgutil --check-signature "$PKG" 2>/dev/null | sed -n 's/^ *Status: //p')"
if [[ -n "${GUITARFX_NOTARY_PROFILE:-}" ]]; then
    echo "  Gatekeeper: $(spctl --assess --type install -vv "$PKG" 2>&1 | sed -n 's/^source=//p')"
fi
echo "  Took $((elapsed / 60))m $((elapsed % 60))s"
echo "═══════════════════════════════════════════════════"

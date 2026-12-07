#!/usr/bin/env bash
# sign-aax.sh — Sign the macOS AAX plugin with PACE's wraptool, or check that it is signed.
#
# Usage: sign-aax.sh [--verify-only] [--strip-ui] <path to .aaxplugin bundle>
#
# Retail Pro Tools loads an AAX only once it carries a PACE signature. wraptool adds
# that signature using the signing credentials on a plugged-in iLok, and has codesign
# sign the bundle in the same pass. Run it after the last change to the bundle and
# before the installer package is built: anything that edits the bundle afterwards,
# another codesign included, breaks the signature.
#
# The Windows counterpart is sign-aax.ps1; the settings share their names.
#
# Settings (environment variables):
#
#   PACE identity, one of:
#     GUITARFX_AAX_WRAP_GUID         Wrap config GUID from PACE Central.
#     GUITARFX_AAX_CUSTOMER_NUMBER   PACE-issued customer number, with
#     GUITARFX_AAX_CUSTOMER_NAME     the company name PACE issued it to.
#
#   Code signing identity:
#     GUITARFX_AAX_SIGN_ID           Developer ID Application identity, by name or hash
#                                    (security find-identity -v -p codesigning).
#
#   Optional:
#     GUITARFX_AAX_KEYCHAIN          Keychain file holding that identity. Without it
#                                    codesign searches the user's keychain list.
#     GUITARFX_AAX_CODESIGN_OPTIONS  Options wraptool adds to its codesign call.
#                                    Default: --timestamp --options runtime, which
#                                    notarization needs.
#     GUITARFX_AAX_ACCOUNT           iLok account ID. Without it wraptool uses its
#                                    default account. This script never passes the
#                                    account password: wraptool keeps it in the
#                                    keychain once it has been given one.
#     GUITARFX_WRAPTOOL              wraptool to use. Found on PATH or in the default
#                                    install folder when not set.
#
# --strip-ui removes the bundle's Contents/Resources/ui before signing, for the macOS
# installer, which ships the UI once in /Library/Application Support (build_macos.sh).
# Without it the UI's development files are pruned and the rest kept.
#
# With --verify-only nothing is changed. Exit code 0: signed. 1: not signed.
# 2: the check itself failed.

set -euo pipefail

VERIFY_ONLY=false
STRIP_UI=false
BUNDLE=""

while [[ $# -gt 0 ]]; do
    case "$1" in
        --verify-only) VERIFY_ONLY=true ;;
        --strip-ui) STRIP_UI=true ;;
        -h|--help)
            sed -n '2,/^$/p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
            exit 0
            ;;
        -*) echo "ERROR: Unknown option: $1" >&2; exit 2 ;;
        *)
            if [[ -n "$BUNDLE" ]]; then
                echo "ERROR: Only one bundle can be given." >&2
                exit 2
            fi
            BUNDLE="$1"
            ;;
    esac
    shift
done

FAIL_CODE=1
if [[ "$VERIFY_ONLY" == true ]]; then FAIL_CODE=2; fi

fail() {
    echo "ERROR: $*" >&2
    exit "$FAIL_CODE"
}

find_wraptool() {
    if [[ -n "${GUITARFX_WRAPTOOL:-}" ]]; then
        [[ -x "$GUITARFX_WRAPTOOL" ]] || fail "GUITARFX_WRAPTOOL not found: \"$GUITARFX_WRAPTOOL\""
        printf '%s\n' "$GUITARFX_WRAPTOOL"
        return
    fi

    if command -v wraptool >/dev/null 2>&1; then
        command -v wraptool
        return
    fi

    local fusion="/Applications/PACEAntiPiracy/Eden/Fusion"
    local found=""
    local candidate
    if [[ -x "$fusion/Current/bin/wraptool" ]]; then
        found="$fusion/Current/bin/wraptool"
    else
        # The glob sorts by name, so the last match is the newest version.
        for candidate in "$fusion"/Versions/*/bin/wraptool; do
            if [[ -x "$candidate" ]]; then found="$candidate"; fi
        done
    fi
    printf '%s\n' "$found"
}

[[ -n "$BUNDLE" ]] || fail "No bundle given. Usage: $(basename "${BASH_SOURCE[0]}") [--verify-only] <path to .aaxplugin bundle>"
[[ -d "$BUNDLE" ]] || fail "AAX bundle not found: \"$BUNDLE\""
BUNDLE="${BUNDLE%/}"

WRAPTOOL="$(find_wraptool)"
[[ -n "$WRAPTOOL" ]] || fail "wraptool not found. Install the PACE AAX code signing tools, or set GUITARFX_WRAPTOOL to its path."

# Exit code 0: signed. 1: not signed.
verify_signature() {
    "$WRAPTOOL" verify --verbose --in "$BUNDLE" 2>&1 | sed 's/^/  /'
    return "${PIPESTATUS[0]}"
}

if [[ "$VERIFY_ONLY" == true ]]; then
    if verify_signature; then exit 0; fi
    exit 1
fi

# Settle the bundle's UI first: removing files after signing (build_macos.sh prunes
# what it stages) would break the signature.
if [[ "$STRIP_UI" == true ]]; then
    rm -rf "$BUNDLE/Contents/Resources/ui"
    echo "Removed the bundle's UI; the installer ships it shared."
else
    bash "$(dirname "${BASH_SOURCE[0]}")/prune-ui.sh" "$BUNDLE"
fi

# A bundle signed by an earlier run and not changed since is left alone. On Windows
# wraptool fails when asked to sign a binary a second time, and the same is assumed
# here. Both checks have to pass: codesign's also covers the bundle's resources.
if "$WRAPTOOL" verify --in "$BUNDLE" >/dev/null 2>&1 \
    && codesign --verify --strict "$BUNDLE" >/dev/null 2>&1; then
    echo "The AAX is already signed and has not changed since; leaving it as it is."
    exit 0
fi

args=(sign --verbose)
if [[ -n "${GUITARFX_AAX_ACCOUNT:-}" ]]; then
    args+=(--account "$GUITARFX_AAX_ACCOUNT")
fi

if [[ -n "${GUITARFX_AAX_WRAP_GUID:-}" ]]; then
    args+=(--wcguid "$GUITARFX_AAX_WRAP_GUID")
elif [[ -n "${GUITARFX_AAX_CUSTOMER_NUMBER:-}" ]]; then
    [[ -n "${GUITARFX_AAX_CUSTOMER_NAME:-}" ]] \
        || fail "GUITARFX_AAX_CUSTOMER_NUMBER needs GUITARFX_AAX_CUSTOMER_NAME, the company name PACE issued it to."
    args+=(--customernumber "$GUITARFX_AAX_CUSTOMER_NUMBER" --customername "$GUITARFX_AAX_CUSTOMER_NAME")
else
    fail "No PACE identity: set GUITARFX_AAX_WRAP_GUID, or GUITARFX_AAX_CUSTOMER_NUMBER with GUITARFX_AAX_CUSTOMER_NAME."
fi

[[ -n "${GUITARFX_AAX_SIGN_ID:-}" ]] \
    || fail "No code signing identity: set GUITARFX_AAX_SIGN_ID to the Developer ID Application identity."
args+=(--signid "$GUITARFX_AAX_SIGN_ID")

if [[ -n "${GUITARFX_AAX_KEYCHAIN:-}" ]]; then
    [[ -f "$GUITARFX_AAX_KEYCHAIN" ]] || fail "GUITARFX_AAX_KEYCHAIN not found: \"$GUITARFX_AAX_KEYCHAIN\""
    args+=(--keychain "$GUITARFX_AAX_KEYCHAIN")
fi

CODESIGN_OPTIONS="--timestamp --options runtime"
if [[ -n "${GUITARFX_AAX_CODESIGN_OPTIONS:-}" ]]; then
    CODESIGN_OPTIONS="$GUITARFX_AAX_CODESIGN_OPTIONS"
fi
args+=(--extrasigningoptions "$CODESIGN_OPTIONS")

# No --out: wraptool signs the bundle where it is.
args+=(--in "$BUNDLE")

echo "Running: \"$WRAPTOOL\" ${args[*]}"
"$WRAPTOOL" "${args[@]}" || fail "wraptool sign failed with exit code $?."

echo "Checking the signature..."
verify_signature || fail "wraptool signed the AAX, but its PACE signature does not verify: \"$BUNDLE\""
codesign --verify --strict --verbose=2 "$BUNDLE" \
    || fail "wraptool signed the AAX, but codesign does not accept it: \"$BUNDLE\""
echo "The AAX is signed."

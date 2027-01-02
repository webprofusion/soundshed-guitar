#!/usr/bin/env bash
# nano-rune/ios/build.sh — build the Rust Rune UI (Soundshed Nano Rune) as an iOS / iPadOS app,
# and optionally install and launch it in the Simulator.
#
# Usage: nano-rune/ios/build.sh [sim|device] [debug|release] [run] [reconfigure] [legacy]
#
#   sim | device     The Simulator (default) or an iPhone/iPad (arm64). A device build is signed
#                    with SSG_IOS_SIGN_ID (a codesign identity, e.g. "Apple Development: …") and
#                    needs SSG_IOS_PROFILE (a .mobileprovision for com.soundshed.nanorune).
#   debug | release  Build configuration (default release: the DSP is unoptimised in debug).
#   run              After a Simulator build, boot one if none is running (SSG_IOS_SIMULATOR is
#                    its UDID; an iPad by default), install the app and launch it.
#   reconfigure      Re-run CMake's configure step for the engine before building.
#   legacy           Build for iOS 12 (the iPad mini 2 and its generation), in trees of its own
#                    (build-<platform>-legacy, target/ios-legacy, out/<platform>-legacy): the
#                    core gets std::filesystem built in (ios/cmake/IosFilesystemBackDeploy.cmake)
#                    and a device build has no scene manifest, so Rune opens its own UIWindow.
#                    Install on an iOS 12 device with ios-deploy (devicectl cannot reach one):
#                      ios-deploy --id <udid> --bundle "<path to .app>"
#
# Three parts:
#   1. nano-rune/ios (CMake, Ninja): the core and libsoundshed_rune_bridge.dylib, in
#      nano-rune/ios/build-<sim|device>.
#   2. cargo: the soundshed-nano-rune executable for x86_64-apple-ios / aarch64-apple-ios-sim
#      (the Simulator runs the host's architecture) or aarch64-apple-ios.
#   3. The bundle, nano-rune/ios/out/<sim|device>/Soundshed Nano Rune.app: the executable, the
#      bridge in Frameworks/, the UI's runtime files in ui/, an Info.plist; then signed.
#
# The engine plays through the device (nano-rune/ios/native), and asks for the microphone. The
# built-in one is silent while the sound comes out of the built-in speaker, or an amp would howl.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
RUNE_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
REPO_ROOT="$(cd "${RUNE_DIR}/.." && pwd)"

PLATFORM=sim
CONFIG=Release
RUN=false
RECONFIGURE=false
LEGACY=false

for arg in "$@"; do
    case "$(printf '%s' "$arg" | tr '[:upper:]' '[:lower:]')" in
        sim|simulator) PLATFORM=sim ;;
        device|ios) PLATFORM=device ;;
        debug) CONFIG=Debug ;;
        release) CONFIG=Release ;;
        run) RUN=true ;;
        reconfigure) RECONFIGURE=true ;;
        legacy) LEGACY=true ;;
        -h|--help)
            sed -n '2,31p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
            exit 0
            ;;
        *)
            echo "Unknown argument: $arg (try --help)" >&2
            exit 2
            ;;
    esac
done

if [[ "$RUN" == true && "$PLATFORM" != sim ]]; then
    echo "'run' installs into the Simulator only. For a device:" >&2
    echo "  xcrun devicectl device install app --device <id> <path to .app>" >&2
    exit 2
fi

APP_NAME="Soundshed Nano Rune"
EXE_NAME="soundshed-nano-rune"
BUNDLE_ID="com.soundshed.nanorune"
MIN_IOS="16.0"
VARIANT="$PLATFORM"
if [[ "$LEGACY" == true ]]; then
    MIN_IOS="12.0"
    VARIANT="${PLATFORM}-legacy"
fi
VERSION="$(cat "${REPO_ROOT}/juce/VERSION" 2>/dev/null || echo "0.1.0")"

if [[ "$PLATFORM" == sim ]]; then
    SDK=iphonesimulator
    HOST_ARCH="$(uname -m)"
    if [[ "$HOST_ARCH" == arm64 ]]; then
        ARCH=arm64
        RUST_TARGET=aarch64-apple-ios-sim
    else
        ARCH=x86_64
        RUST_TARGET=x86_64-apple-ios
    fi
else
    SDK=iphoneos
    ARCH=arm64
    RUST_TARGET=aarch64-apple-ios
fi

BUILD_DIR="${SCRIPT_DIR}/build-${VARIANT}"
OUT_DIR="${SCRIPT_DIR}/out/${VARIANT}"
# A change of deployment target rebuilds every crate, so the legacy build keeps its own tree.
CARGO_TARGET_DIR_ARGS=()
CARGO_TARGET_ROOT="${RUNE_DIR}/target"
if [[ "$LEGACY" == true ]]; then
    CARGO_TARGET_ROOT="${RUNE_DIR}/target/ios-legacy"
    CARGO_TARGET_DIR_ARGS=(--target-dir "$CARGO_TARGET_ROOT")
fi
# The legacy build uses a copy of the pinned Rune revision with ios/patches/rune-legacy.patch
# applied, patched in on the command line so Cargo.toml and other builds are unchanged. Rune itself
# needs iOS 16 (see "iOS 12" in nano-rune/README.md for what the patch does).
CARGO_LEGACY_ARGS=()
if [[ "$LEGACY" == true ]]; then
    RUNE_REV="$(sed -n 's/^rune = .*rev = "\([0-9a-f]*\)".*/\1/p' "${RUNE_DIR}/Cargo.toml")"
    [[ -n "$RUNE_REV" ]] || { echo "✗ No Rune rev found in nano-rune/Cargo.toml" >&2; exit 1; }
    RUNE_COPY="${SCRIPT_DIR}/build-rune-legacy"
    RUNE_PATCH="${SCRIPT_DIR}/patches/rune-legacy.patch"
    if [[ ! -d "${RUNE_COPY}/.git" ]]; then
        git init -q "$RUNE_COPY"
    fi
    # Re-applied only when the copy isn't at this rev with exactly this patch, so Cargo's
    # fingerprints (file times) survive between builds.
    RUNE_STAMP="${RUNE_REV} $(shasum -a 256 < "$RUNE_PATCH" | cut -d' ' -f1)"
    if [[ "$(cat "${RUNE_COPY}/.git/ssg-patches" 2>/dev/null)" != "$RUNE_STAMP" ]]; then
        if [[ "$(git -C "$RUNE_COPY" rev-parse -q --verify HEAD)" != "$RUNE_REV" ]]; then
            echo "▶ Fetching Rune ${RUNE_REV:0:9}…"
            git -C "$RUNE_COPY" fetch -q --depth 1 https://github.com/anomalyco/rune "$RUNE_REV"
        fi
        echo "▶ Patching Rune…"
        git -C "$RUNE_COPY" reset -q --hard "$RUNE_REV"
        git -C "$RUNE_COPY" clean -qfd
        git -C "$RUNE_COPY" apply "$RUNE_PATCH"
        echo "$RUNE_STAMP" > "${RUNE_COPY}/.git/ssg-patches"
    fi
    CARGO_LEGACY_ARGS=(
        --config "patch.\"https://github.com/anomalyco/rune\".rune.path=\"${RUNE_COPY}/crates/rune\""
        --features old-ios
    )
fi
APP_PATH="${OUT_DIR}/${APP_NAME}.app"
CARGO_PROFILE_DIR=release
CARGO_PROFILE_ARGS=(--release)
if [[ "$CONFIG" == Debug ]]; then
    CARGO_PROFILE_DIR=debug
    CARGO_PROFILE_ARGS=()
fi

echo "═══ Soundshed Nano Rune for iOS: ${VARIANT} ${CONFIG} (${ARCH}, ${RUST_TARGET}, iOS ${MIN_IOS}+)"

# ── 1. Engine: core + bridge ──────────────────────────────────────────────────
if [[ "$RECONFIGURE" == true || ! -f "${BUILD_DIR}/CMakeCache.txt" ]]; then
    echo "▶ Configuring the engine (${BUILD_DIR#"$REPO_ROOT/"})…"
    cmake -S "$SCRIPT_DIR" -B "$BUILD_DIR" -G Ninja \
        -DCMAKE_SYSTEM_NAME=iOS \
        -DCMAKE_OSX_SYSROOT="$SDK" \
        -DCMAKE_OSX_ARCHITECTURES="$ARCH" \
        -DCMAKE_OSX_DEPLOYMENT_TARGET="$MIN_IOS" \
        -DCMAKE_BUILD_TYPE="$CONFIG"
fi
echo "▶ Building the engine…"
cmake --build "$BUILD_DIR" --target soundshed_rune_bridge
BRIDGE_LIB="${BUILD_DIR}/libsoundshed_rune_bridge.dylib"
[[ -f "$BRIDGE_LIB" ]] || { echo "✗ Bridge not built: $BRIDGE_LIB" >&2; exit 1; }

# ── 2. The Rust UI ────────────────────────────────────────────────────────────
if ! rustup target list --installed | grep -qx "$RUST_TARGET"; then
    echo "▶ Adding Rust target ${RUST_TARGET}…"
    rustup target add "$RUST_TARGET"
fi
echo "▶ Building the Rust UI…"
export IPHONEOS_DEPLOYMENT_TARGET="$MIN_IOS"
if [[ "$LEGACY" == true && -f "${RUNE_DIR}/Cargo.lock" ]]; then
    # The patch moves Rune's crates from git to a path in Cargo.lock: keep the one from Cargo.toml.
    LOCK_BACKUP="$(mktemp)"
    cp "${RUNE_DIR}/Cargo.lock" "$LOCK_BACKUP"
    trap 'cp "$LOCK_BACKUP" "${RUNE_DIR}/Cargo.lock"; rm -f "$LOCK_BACKUP"' EXIT
fi
(cd "$RUNE_DIR" && cargo build "${CARGO_LEGACY_ARGS[@]+"${CARGO_LEGACY_ARGS[@]}"}" \
    "${CARGO_PROFILE_ARGS[@]+"${CARGO_PROFILE_ARGS[@]}"}" \
    "${CARGO_TARGET_DIR_ARGS[@]+"${CARGO_TARGET_DIR_ARGS[@]}"}" --target "$RUST_TARGET" --bin "$EXE_NAME")
EXE="${CARGO_TARGET_ROOT}/${RUST_TARGET}/${CARGO_PROFILE_DIR}/${EXE_NAME}"
[[ -f "$EXE" ]] || { echo "✗ Executable not built: $EXE" >&2; exit 1; }

# ── 3. The app bundle ─────────────────────────────────────────────────────────
echo "▶ Assembling ${APP_PATH#"$REPO_ROOT/"}…"
rm -rf "$APP_PATH"
mkdir -p "${APP_PATH}/Frameworks" "${APP_PATH}/ui"
cp "$EXE" "${APP_PATH}/${EXE_NAME}"
cp "$BRIDGE_LIB" "${APP_PATH}/Frameworks/"

# The UI's runtime files only, as the desktop installers ship them (juce/packaging/prune-ui.sh):
# the Rust UI reads data/, images/ and assets/, and the engine reads presets/, demo/, metronome/.
UI_SRC="${REPO_ROOT}/core/ui"
for item in assets css data demo images metronome presets index.html; do
    if [[ -e "${UI_SRC}/${item}" ]]; then
        cp -R "${UI_SRC}/${item}" "${APP_PATH}/ui/"
    fi
done
# Large local model and IR collections stay out of the app, as in the Windows installer.
rm -rf "${APP_PATH}/ui/assets/amps" "${APP_PATH}/ui/assets/ir"

# Nano Q's launch screen: the app's dark background, so the first frame follows no white flash.
xcrun ibtool --compile "${APP_PATH}/LaunchScreen.storyboardc" --target-device ipad --target-device iphone \
    --minimum-deployment-target "$MIN_IOS" "${REPO_ROOT}/nanoq/ios/app/LaunchScreen.storyboard"

# The app icon: Soundshed Guitar's logo, in the sizes an iPhone and an iPad ask for by name. It is
# drawn on black, because iOS fills an icon's transparent corners with white.
osascript -l JavaScript - "${REPO_ROOT}/core/ui/images/icon.png" "$APP_PATH" \
    "AppIcon60x60@2x:120" "AppIcon60x60@3x:180" "AppIcon76x76~ipad:76" "AppIcon76x76@2x~ipad:152" \
    "AppIcon83.5x83.5@2x~ipad:167" <<'JXA'
ObjC.import('AppKit');
function run([logo, app, ...icons]) {
    const image = $.NSImage.alloc.initWithContentsOfFile(logo);
    for (const icon of icons) {
        const [name, size] = [icon.split(':')[0], Number(icon.split(':')[1])];
        const all = $.NSMakeRect(0, 0, size, size);
        const bitmap = $.NSBitmapImageRep.alloc
            .initWithBitmapDataPlanesPixelsWidePixelsHighBitsPerSampleSamplesPerPixelHasAlphaIsPlanarColorSpaceNameBytesPerRowBitsPerPixel(
                null, size, size, 8, 4, true, false, $.NSDeviceRGBColorSpace, 0, 0);
        const context = $.NSGraphicsContext.graphicsContextWithBitmapImageRep(bitmap);
        context.imageInterpolation = $.NSImageInterpolationHigh;
        $.NSGraphicsContext.setCurrentContext(context);
        $.NSColor.blackColor.set;
        $.NSRectFill(all);
        image.drawInRectFromRectOperationFraction(all, $.NSZeroRect, $.NSCompositingOperationSourceOver, 1);
        const png = bitmap.representationUsingTypeProperties($.NSBitmapImageFileTypePNG, $());
        if (!png.writeToFileAtomically(`${app}/${name}.png`, true)) throw new Error(`Icon not written: ${name}`);
    }
}
JXA

DEVICE_FAMILY_SIM="iphonesimulator"
[[ "$PLATFORM" == device ]] && DEVICE_FAMILY_SIM="iphoneos"
# Rune's UIKit host (rune/IOS.md) attaches its RuneView from the scene delegate the manifest
# names; without it on iOS 13+ UIKit makes a default scene with no view in it and the app stays
# black. iOS 12 has no scenes: there Rune opens its own UIWindow, which it does only when the
# manifest is absent. The Simulator always runs a newer iOS, so its legacy build has one too.
SCENE_MANIFEST=""
if [[ "$LEGACY" != true || "$PLATFORM" != device ]]; then
    SCENE_MANIFEST='    <key>UIApplicationSceneManifest</key>
    <dict>
        <key>UIApplicationSupportsMultipleScenes</key><false/>
        <key>UISceneConfigurations</key>
        <dict>
            <key>UIWindowSceneSessionRoleApplication</key>
            <array>
                <dict>
                    <key>UISceneConfigurationName</key><string>Default Configuration</string>
                    <key>UISceneDelegateClassName</key><string>RuneIosSceneDelegate</string>
                </dict>
            </array>
        </dict>
    </dict>
'
fi
cat > "${APP_PATH}/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key><string>en</string>
    <key>CFBundleDisplayName</key><string>Nano Rune</string>
    <key>CFBundleExecutable</key><string>${EXE_NAME}</string>
    <key>CFBundleIcons</key>
    <dict><key>CFBundlePrimaryIcon</key><dict><key>CFBundleIconFiles</key>
        <array><string>AppIcon60x60</string></array></dict></dict>
    <key>CFBundleIcons~ipad</key>
    <dict><key>CFBundlePrimaryIcon</key><dict><key>CFBundleIconFiles</key>
        <array><string>AppIcon60x60</string><string>AppIcon76x76</string><string>AppIcon83.5x83.5</string></array></dict></dict>
    <key>CFBundleIdentifier</key><string>${BUNDLE_ID}</string>
    <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
    <key>CFBundleName</key><string>${APP_NAME}</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>${VERSION}</string>
    <key>CFBundleVersion</key><string>${VERSION}</string>
    <key>CFBundleSupportedPlatforms</key><array><string>${DEVICE_FAMILY_SIM}</string></array>
    <key>LSRequiresIPhoneOS</key><true/>
    <key>MinimumOSVersion</key><string>${MIN_IOS}</string>
    <key>UIDeviceFamily</key><array><integer>1</integer><integer>2</integer></array>
    <!-- A launch screen, or iOS runs the app letterboxed at a legacy size. -->
    <key>UILaunchStoryboardName</key><string>LaunchScreen</string>
    <key>UIRequiresFullScreen</key><true/>
${SCENE_MANIFEST}    <!-- 120 Hz on ProMotion iPhones (Rune's CADisplayLink asks for it). -->
    <key>CADisableMinimumFrameDurationOnPhone</key><true/>
    <key>UISupportedInterfaceOrientations</key>
    <array>
        <string>UIInterfaceOrientationLandscapeLeft</string>
        <string>UIInterfaceOrientationLandscapeRight</string>
        <string>UIInterfaceOrientationPortrait</string>
    </array>
    <key>UISupportedInterfaceOrientations~ipad</key>
    <array>
        <string>UIInterfaceOrientationLandscapeLeft</string>
        <string>UIInterfaceOrientationLandscapeRight</string>
        <string>UIInterfaceOrientationPortrait</string>
        <string>UIInterfaceOrientationPortraitUpsideDown</string>
    </array>
    <!-- The amp keeps playing behind another app. -->
    <key>UIBackgroundModes</key><array><string>audio</string></array>
    <key>NSMicrophoneUsageDescription</key><string>Soundshed processes your guitar's signal from the audio input.</string>
</dict>
</plist>
PLIST
printf 'APPL????' > "${APP_PATH}/PkgInfo"

# ── Sign ──────────────────────────────────────────────────────────────────────
if [[ "$PLATFORM" == sim ]]; then
    codesign --force --sign - --timestamp=none "${APP_PATH}/Frameworks/libsoundshed_rune_bridge.dylib"
    codesign --force --sign - --timestamp=none "$APP_PATH"
else
    : "${SSG_IOS_SIGN_ID:?A device build needs SSG_IOS_SIGN_ID (a codesign identity)}"
    : "${SSG_IOS_PROFILE:?A device build needs SSG_IOS_PROFILE (a .mobileprovision for ${BUNDLE_ID})}"
    cp "$SSG_IOS_PROFILE" "${APP_PATH}/embedded.mobileprovision"
    ENTITLEMENTS="$(mktemp)"
    PROFILE_PLIST="$(mktemp)"
    security cms -D -i "$SSG_IOS_PROFILE" > "$PROFILE_PLIST"
    /usr/libexec/PlistBuddy -x -c "Print :Entitlements" "$PROFILE_PLIST" > "$ENTITLEMENTS"
    codesign --force --sign "$SSG_IOS_SIGN_ID" --timestamp=none "${APP_PATH}/Frameworks/libsoundshed_rune_bridge.dylib"
    codesign --force --sign "$SSG_IOS_SIGN_ID" --timestamp=none --entitlements "$ENTITLEMENTS" "$APP_PATH"
    rm -f "$ENTITLEMENTS" "$PROFILE_PLIST"
fi
echo "  ✓ ${APP_PATH#"$REPO_ROOT/"} ($(du -sh "$APP_PATH" | cut -f1))"

# ── Run in the Simulator ──────────────────────────────────────────────────────
if [[ "$RUN" == true ]]; then
    booted="$(xcrun simctl list devices booted | grep -Eo '\(([0-9A-F-]{36})\)' | head -n 1 | tr -d '()')" || true
    if [[ -z "$booted" ]]; then
        wanted="${SSG_IOS_SIMULATOR:-}"
        if [[ -z "$wanted" ]]; then
            wanted="$(xcrun simctl list devices available | grep -E '^\s+iPad' | head -n 1 | grep -Eo '\(([0-9A-F-]{36})\)' | tr -d '()')" || true
        fi
        if [[ -z "$wanted" ]]; then
            echo "No Simulator to boot. Install a runtime with: xcodebuild -downloadPlatform iOS" >&2
            exit 1
        fi
        echo "▶ Booting Simulator ${wanted}…"
        xcrun simctl boot "$wanted"
        open -a Simulator
        booted="$wanted"
    fi
    echo "▶ Installing and launching in ${booted}…"
    xcrun simctl install "$booted" "$APP_PATH"
    xcrun simctl launch "$booted" "$BUNDLE_ID"
fi

#!/bin/sh
# macos-preinstall.sh — preinstall script of the macOS installer's shared resources
# package (resources.pkg, built by build_macos.sh). That package is hidden and always
# installed, so this runs on every install, before the bundles go in.
#
# It removes what earlier versions or development builds left that would otherwise
# stay beside the new install:
#   - the shared UI this package replaces. It is a folder, not a bundle, so Installer
#     would keep the files an earlier version had and this one does not. The Rune UI
#     library beside it goes too: a version built without it must not load an old one;
#   - the shared UI that 1.1.0 to 1.3.x installed in Application Support/Soundshed/Guitar
#     (package com.soundshed.guitar.shared), which nothing reads any more;
#   - copies of the app and plugins in the installing user's own folders. Hosts scan
#     ~/Library/Audio/Plug-Ins as well as /Library/Audio/Plug-Ins, so they list the
#     plugin twice and may load the older copy;
#   - bundles under the name used before February 2026 (SoundshedGuitar).
#
# A bundle is removed only when its identifier is ours. The bundles this installer
# installs are not touched here: Installer replaces each one whole. Nothing here can
# fail the install. Output goes to /var/log/install.log.
#
# $3 is the target volume; the installer installs only to the startup volume.

BUNDLE_ID="com.soundshed.guitar"
PRODUCT="Soundshed Guitar"
OLD_PRODUCT="SoundshedGuitar"
TARGET="${3%/}"

log() {
    echo "Soundshed Guitar preinstall: $*"
}

remove_dir() {
    if [ -e "$1" ]; then
        rm -rf "$1" && log "removed $1"
    fi
}

# Removes the bundle only when it is ours.
remove_bundle() {
    [ -d "$1" ] || return 0
    id="$(/usr/libexec/PlistBuddy -c "Print :CFBundleIdentifier" "$1/Contents/Info.plist" 2>/dev/null)"
    if [ "$id" = "$BUNDLE_ID" ]; then
        rm -rf "$1" && log "removed $1"
    else
        log "left $1 (identifier \"$id\")"
    fi
}

# Every plugin format in the plugin folders under $1 (/Library or ~/Library), by name $2.
remove_plugins() {
    remove_bundle "$1/Audio/Plug-Ins/VST3/$2.vst3"
    remove_bundle "$1/Audio/Plug-Ins/Components/$2.component"
    remove_bundle "$1/Audio/Plug-Ins/CLAP/$2.clap"
    remove_bundle "$1/Application Support/Avid/Audio/Plug-Ins/$2.aaxplugin"
}

# The shared UI this package installs.
remove_dir "$TARGET/Library/Application Support/$PRODUCT/resources/ui"
remove_dir "$TARGET/Library/Application Support/$PRODUCT/resources/libsoundshed_nano_rune_ui.dylib"

# The shared UI of 1.1.0 to 1.3.x, its folder if nothing else is in it, and its receipt.
remove_dir "$TARGET/Library/Application Support/Soundshed/Guitar"
rmdir "$TARGET/Library/Application Support/Soundshed" 2>/dev/null
if pkgutil --volume "$TARGET/" --pkg-info com.soundshed.guitar.shared >/dev/null 2>&1; then
    pkgutil --volume "$TARGET/" --forget com.soundshed.guitar.shared >/dev/null 2>&1 \
        && log "forgot package com.soundshed.guitar.shared"
fi

# The old name, in the system folders.
remove_bundle "$TARGET/Applications/$OLD_PRODUCT.app"
remove_plugins "$TARGET/Library" "$OLD_PRODUCT"

# Copies in the folders of the user at the screen. Without one (an install over ssh,
# say) there is no user to clean up after.
user="$(stat -f %Su /dev/console 2>/dev/null)"
case "$user" in
    "" | root | loginwindow) ;;
    *)
        home="$(dscl . -read "/Users/$user" NFSHomeDirectory 2>/dev/null | sed -n 's/^NFSHomeDirectory: //p')"
        if [ -n "$home" ] && [ -d "$TARGET$home" ]; then
            for name in "$PRODUCT" "$OLD_PRODUCT"; do
                remove_bundle "$TARGET$home/Applications/$name.app"
                remove_plugins "$TARGET$home/Library" "$name"
            done
        fi
        ;;
esac

exit 0

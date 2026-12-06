# macos-build-lock.sh — Sourced by build_macos.sh and build_macos_release.sh.
#
# Two macOS builds in one checkout overwrite each other: they share juce/builds and
# macos-dist, so one can relink a bundle after the other has signed it, or replace a
# package the other is notarizing. acquire_macos_build_lock refuses to start a second
# build while one is running. A nested call (build_macos_release.sh running
# build_macos.sh) finds the lock already held by its parent and goes on.

acquire_macos_build_lock() {
    local workspace="$1"
    local lock_dir="${workspace}/.build_macos.lock"

    if [[ -n "${GUITARFX_MACOS_BUILD_LOCK:-}" && "$GUITARFX_MACOS_BUILD_LOCK" == "$lock_dir" ]]; then
        return 0
    fi

    if ! mkdir "$lock_dir" 2>/dev/null; then
        local holder
        holder="$(cat "$lock_dir/pid" 2>/dev/null || true)"
        if [[ -n "$holder" ]] && kill -0 "$holder" 2>/dev/null; then
            echo "ERROR: Another macOS build is running in this checkout (pid ${holder}). Wait for it to finish." >&2
            exit 1
        fi
        # Left behind by a build that was killed.
        rm -rf "$lock_dir"
        mkdir "$lock_dir"
    fi

    echo "$$" > "$lock_dir/pid"
    export GUITARFX_MACOS_BUILD_LOCK="$lock_dir"
    # shellcheck disable=SC2064 # expand lock_dir now
    trap "rm -rf '$lock_dir'" EXIT
}

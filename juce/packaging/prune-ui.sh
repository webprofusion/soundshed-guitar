#!/usr/bin/env bash
# prune-ui.sh — Remove the core/ui development files copied into each bundle's
# Contents/Resources/ui, leaving what the UI needs at run time.
#
# Usage: prune-ui.sh <folder to search for bundles>
#
# Run before the bundles are signed: removing files afterwards breaks the signature.
# The node_modules folder in particular holds native binaries that would fail
# notarization. Used by build_macos.sh and .github/workflows/build-macos.yml.

set -euo pipefail

ROOT="${1:-}"
if [[ -z "$ROOT" || ! -d "$ROOT" ]]; then
    echo "ERROR: Usage: $(basename "${BASH_SOURCE[0]}") <folder to search for bundles>" >&2
    exit 2
fi

removed=0
while IFS= read -r -d '' ui_dir; do
    rm -rf \
        "$ui_dir/node_modules" \
        "$ui_dir/ts" \
        "$ui_dir/tests" \
        "$ui_dir/Testing" \
        "$ui_dir/scripts" \
        "$ui_dir/ui-components"
    rm -f \
        "$ui_dir/package.json" \
        "$ui_dir/package-lock.json" \
        "$ui_dir/tsconfig.json" \
        "$ui_dir/tsconfig.eslint.json" \
        "$ui_dir/vitest.config.ts" \
        "$ui_dir/eslint.config.mjs" \
        "$ui_dir/.prettierrc.json" \
        "$ui_dir/index.template.html"
    removed=$((removed + 1))
    echo "  Pruned non-runtime UI files → $ui_dir"
done < <(find "$ROOT" -type d -path "*/Contents/Resources/ui" -print0)

echo "  Pruned $removed ui director$( [[ $removed -eq 1 ]] && echo 'y' || echo 'ies' )"

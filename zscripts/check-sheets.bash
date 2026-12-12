#!/usr/bin/env bash
# check-sheets.bash - regenerate every reference sheet SVG, verify its MD5 against AGENTS.md,
# and verify clean rasterization via rsvg-convert (required when --require-rsvg is passed).
set -euo pipefail

root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
cd "$root"

if [ -z "${FONTCONFIG_FILE:-}" ] && [ -f "$root/assets/fonts/fonts.conf" ]; then
    export FONTCONFIG_FILE="$root/assets/fonts/fonts.conf"
fi

require_rsvg=0
for arg in "$@"; do
    case "$arg" in
        --require-rsvg) require_rsvg=1 ;;
        *)
            printf 'check-sheets.bash: unknown argument: %s\n' "$arg" >&2
            exit 2
            ;;
    esac
done

has_rsvg=0
if command -v rsvg-convert >/dev/null 2>&1; then
    has_rsvg=1
elif [ "$require_rsvg" -eq 1 ]; then
    printf 'check-sheets.bash: rsvg-convert is required but not installed\n' >&2
    exit 1
else
    printf '==> skipping rsvg-convert rasterization check: rsvg-convert not installed\n'
fi

sheet_md5() {
    local asset=$1
    awk -v asset="$asset" '
        index($0, asset) { capture = 1 }
        capture && match($0, /[0-9a-f]{32}/) {
            print substr($0, RSTART, RLENGTH)
            exit
        }
    ' AGENTS.md
}

check_sheet() {
    local example=$1
    local asset=$2
    cargo run --quiet --example "$example"
    local expected actual
    expected=$(sheet_md5 "$asset")
    if [ -z "$expected" ]; then
        printf 'check-sheets.bash: no md5 for %s in AGENTS.md\n' "$asset" >&2
        exit 1
    fi
    actual=$(md5sum "$asset" | awk '{print $1}')
    if [ "$actual" != "$expected" ]; then
        printf 'check-sheets.bash: %s md5 mismatch: expected %s, got %s\n' "$asset" "$expected" "$actual" >&2
        exit 1
    fi
    if [ "$has_rsvg" -eq 1 ]; then
        rsvg-convert --format=png "$asset" >/dev/null
        printf '%s md5: %s (rsvg-convert OK)\n' "$asset" "$actual"
    else
        printf '%s md5: %s\n' "$asset" "$actual"
    fi
}

check_sheet style_sheet assets/style-sheet.svg
check_sheet math_sheet assets/math-sheet.svg
check_sheet plot_sheet assets/plot-sheet.svg
check_sheet bar_hist_sheet assets/bar-hist-sheet.svg
check_sheet contour_sheet assets/contour-sheet.svg
check_sheet diagram_sheet assets/diagram-sheet.svg
check_sheet surface3d_sheet assets/surface3d-sheet.svg

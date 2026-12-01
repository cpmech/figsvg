#!/usr/bin/env bash
# all.bash - run every gate for the crate and stop at the first failure.
set -euo pipefail

root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
cd "$root"

fail() {
    printf 'all.bash: FAILED: %s\n' "$1" >&2
    exit 1
}

gate() {
    local name=$1
    shift
    printf '==> %s\n' "$name"
    "$@" || fail "$name"
}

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
    if ! cargo run --quiet --example "$example"; then
        return 1
    fi
    local expected actual
    expected=$(sheet_md5 "$asset")
    if [ -z "$expected" ]; then
        printf 'all.bash: no md5 for %s in AGENTS.md\n' "$asset" >&2
        return 1
    fi
    actual=$(md5sum "$asset" | awk '{print $1}')
    if [ "$actual" != "$expected" ]; then
        printf 'all.bash: %s md5 mismatch: expected %s, got %s\n' "$asset" "$expected" "$actual" >&2
        return 1
    fi
    printf '%s md5: %s\n' "$asset" "$actual"
}

gate "cargo fmt --all -- --check" cargo fmt --all -- --check
gate "cargo clippy --all-targets -- -D warnings" cargo clippy --all-targets -- -D warnings
gate "cargo test" cargo test
gate "cargo doc --no-deps" cargo doc --no-deps

if rustup target list --installed 2>/dev/null | grep -qx 'wasm32-unknown-unknown'; then
    gate "cargo check --target wasm32-unknown-unknown" cargo check --target wasm32-unknown-unknown
else
    printf '==> skipping cargo check --target wasm32-unknown-unknown: target not installed\n'
fi

gate "zscripts/check-american-english.bash ." bash zscripts/check-american-english.bash .
gate "style sheet md5" check_sheet style_sheet assets/style-sheet.svg
gate "math sheet md5" check_sheet math_sheet assets/math-sheet.svg

printf 'all.bash: every gate passed\n'

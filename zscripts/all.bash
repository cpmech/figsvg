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

frozen_style_md5() {
    grep -oE '\b[0-9a-f]{32}\b' AGENTS.md | head -n 1 || true
}

check_style_sheet() {
    if ! cargo run --quiet --example style_sheet; then
        return 1
    fi
    local expected actual
    expected=$(frozen_style_md5)
    if [ -z "$expected" ]; then
        printf 'all.bash: no style-sheet md5 in AGENTS.md\n' >&2
        return 1
    fi
    actual=$(md5sum assets/style-sheet.svg | awk '{print $1}')
    if [ "$actual" != "$expected" ]; then
        printf 'all.bash: style-sheet md5 mismatch: expected %s, got %s\n' "$expected" "$actual" >&2
        return 1
    fi
    printf 'style-sheet md5: %s\n' "$actual"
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
gate "style sheet md5" check_style_sheet

printf 'all.bash: every gate passed\n'

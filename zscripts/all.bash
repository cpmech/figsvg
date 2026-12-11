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

gate "cargo fmt --all -- --check" cargo fmt --all -- --check
gate "cargo clippy --all-targets -- -D warnings" cargo clippy --all-targets -- -D warnings
gate "cargo test" cargo test
gate "cargo doc --no-deps" cargo doc --no-deps

if rustup target list --installed 2>/dev/null | grep -qx 'wasm32-unknown-unknown'; then
    gate "cargo check --target wasm32-unknown-unknown" cargo check --target wasm32-unknown-unknown
else
    printf '==> skipping cargo check --target wasm32-unknown-unknown: target not installed\n'
fi

if cargo llvm-cov --version >/dev/null 2>&1; then
    gate "cargo llvm-cov (min-lines 98)" cargo llvm-cov --workspace --ignore-filename-regex 'examples/' --fail-under-lines 98
else
    printf '==> skipping cargo llvm-cov: cargo-llvm-cov not installed\n'
fi

gate "zscripts/check-american-english.bash ." bash zscripts/check-american-english.bash .
gate "SVG round-trip numerical accuracy" bash zscripts/check-svg-accuracy.bash
gate "reference sheets md5 & rsvg-convert" bash zscripts/check-sheets.bash

printf 'all.bash: every gate passed\n'

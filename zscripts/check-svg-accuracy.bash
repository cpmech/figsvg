#!/usr/bin/env bash
# check-svg-accuracy.bash - verify SVG round-trip numerical accuracy against analytic y = f(x) curves.
set -euo pipefail

root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
cd "$root"

cargo test --test test_svg_roundtrip_accuracy -- --nocapture

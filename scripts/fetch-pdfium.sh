#!/usr/bin/env bash
# Thin wrapper: `cargo xtask fetch-pdfium` does the work (pinned version +
# sha256 for macOS arm64/x64/universal, Windows x64/arm64 and Linux).
#
#   scripts/fetch-pdfium.sh              # host target (arm64 or x64)
#   scripts/fetch-pdfium.sh --universal  # macOS arm64 + x64 (release bundles)
#   scripts/fetch-pdfium.sh --target win-x64
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
exec cargo run -q -p xtask -- fetch-pdfium "$@"

#!/usr/bin/env bash
# Build the browser extension into extension/dist. Every package build runs this first:
# the app copies these files from <resource_dir>/extension when a browser connects.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

pnpm -C extension install --frozen-lockfile
pnpm -C extension build
if [ ! -f extension/dist/manifest.json ]; then
  echo "::error::extension build produced no extension/dist/manifest.json" >&2
  exit 1
fi

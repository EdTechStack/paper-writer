#!/usr/bin/env bash
# Build the UI and put the Typst engine into the Linux bundle resources (Issue 9 §6).
# Run by `tauri build` on Linux (beforeBuildCommand); the engine is built with
# the same glibc baseline as the app and installed under /usr/lib/Paper Writer.
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$root"

pnpm -C ui build
cargo build -q -p typst-engine --profile release-engine

target_dir="${CARGO_TARGET_DIR:-$root/target}"
host="$(rustc -vV | sed -n 's/^host: //p')"
bin=""
for candidate in \
  "$target_dir/$host/release-engine/tw-typst-engine" \
  "$target_dir/release-engine/tw-typst-engine" \
  "$target_dir/release-engine/$host/tw-typst-engine"; do
  if [ -x "$candidate" ]; then bin="$candidate"; break; fi
done
if [ -z "$bin" ]; then
  echo "before-build: tw-typst-engine not found under $target_dir" >&2
  exit 1
fi

dest="$root/crates/app/resources/linux"
mkdir -p "$dest"
install -m 0755 "$bin" "$dest/tw-typst-engine"
echo "before-build: $(du -h "$bin" | cut -f1) engine → $dest/tw-typst-engine"

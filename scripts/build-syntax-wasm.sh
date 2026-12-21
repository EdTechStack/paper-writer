#!/usr/bin/env bash
# Build crates/typst-syntax-wasm for the editor and write the committed package
# to ui/src/features/write/syntax/pkg/ (Issue 2 §2.1):
#
#   scripts/build-syntax-wasm.sh
#
# Needs: rustup target wasm32-unknown-unknown, wasm-bindgen CLI matching the
# crate's `wasm-bindgen` version, and (optional, recommended) `wasm-opt` from
# binaryen (`brew install binaryen`). Budget: ~300 KB .wasm.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
export PATH="$HOME/.cargo/bin:$PATH"
out="$root/ui/src/features/write/syntax/pkg"

want="$(sed -n 's/^wasm-bindgen = "=\(.*\)"/\1/p' "$root/crates/typst-syntax-wasm/Cargo.toml")"
have="$(wasm-bindgen --version 2>/dev/null | awk '{print $2}')" || true
if [ "$have" != "$want" ]; then
  echo "error: wasm-bindgen CLI $want required (found: ${have:-none})." >&2
  echo "  cargo install -f wasm-bindgen-cli --version $want   (or download the release binary)" >&2
  exit 1
fi
rustup target list --installed | grep -q '^wasm32-unknown-unknown$' || rustup target add wasm32-unknown-unknown

# Size-optimized release build (the workspace release profile is tuned for speed).
cd "$root"
# Privacy: never embed the builder's home directory (cargo registry, rustup
# toolchain, repo) in the committed .wasm. Paths are remapped to /build.
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME=/build"
cargo build -q -p typst-syntax-wasm --lib --target wasm32-unknown-unknown --release \
  --config 'profile.release.opt-level="z"' \
  --config 'profile.release.panic="abort"' \
  --config 'profile.release.codegen-units=1' \
  --config 'profile.release.lto="fat"' \
  --config 'profile.release.strip=false'
target_dir="$(cargo metadata --format-version 1 --no-deps | python3 -I -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')"
wasm="$target_dir/wasm32-unknown-unknown/release/typst_syntax_wasm.wasm"

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
wasm-bindgen "$wasm" --out-dir "$tmp" --out-name typst_syntax --target web --omit-default-module-path
if command -v wasm-opt >/dev/null; then
  wasm-opt -Oz --strip-debug --strip-producers --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext --enable-mutable-globals \
    "$tmp/typst_syntax_bg.wasm" -o "$tmp/typst_syntax_bg.opt.wasm"
  mv "$tmp/typst_syntax_bg.opt.wasm" "$tmp/typst_syntax_bg.wasm"
else
  echo "note: wasm-opt not found; skipping (brew install binaryen)" >&2
fi

mkdir -p "$out"
rm -f "$out"/typst_syntax*
cp "$tmp"/typst_syntax.js "$tmp"/typst_syntax.d.ts "$tmp"/typst_syntax_bg.wasm "$out/"
[ -f "$tmp/typst_syntax_bg.wasm.d.ts" ] && cp "$tmp/typst_syntax_bg.wasm.d.ts" "$out/"
if strings "$out/typst_syntax_bg.wasm" | grep -qE '/(Users|home)/'; then
  echo "error: typst_syntax_bg.wasm contains a personal home path (remap failed)" >&2
  exit 1
fi
size=$(wc -c < "$out/typst_syntax_bg.wasm" | tr -d ' ')
echo "wrote $out (typst_syntax_bg.wasm: $((size / 1024)) KB)"

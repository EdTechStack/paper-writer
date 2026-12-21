#!/usr/bin/env bash
# Ensure the Vite dev server is serving on $TW_DEV_PORT (default 1420). Idempotent.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
port="${TW_DEV_PORT:-1420}"
if ! curl -fsS "http://localhost:$port" >/dev/null 2>&1; then
  (cd "$root/ui" && TW_DEV_PORT="$port" nohup pnpm dev </dev/null >"/tmp/tw-vite-$port.log" 2>&1 &)
  for _ in $(seq 1 75); do curl -fsS "http://localhost:$port" >/dev/null 2>&1 && break; sleep 0.2; done
fi

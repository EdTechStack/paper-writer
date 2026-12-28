#!/usr/bin/env bash
# Fail when a built Mac app does not carry the browser extension, or carries a
# manifest with the wrong version. Usage: scripts/check-mac-app.sh "Paper Writer.app"
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
app="${1:?usage: check-mac-app.sh <Paper Writer.app>}"
manifest="$app/Contents/Resources/extension/manifest.json"
if [ ! -f "$manifest" ]; then
  echo "::error::browser extension missing from $app (no $manifest)" >&2
  exit 1
fi
want="$(python3 - "$root/Cargo.toml" <<'PY'
import re, sys
text = open(sys.argv[1]).read()
match = re.search(r'\[workspace\.package\][\s\S]*?^version\s*=\s*"([^"]+)"', text, re.M)
if not match:
    sys.exit("workspace version missing from Cargo.toml")
print(match.group(1))
PY
)"
got="$(python3 - "$manifest" <<'PY'
import json, sys
data = json.load(open(sys.argv[1]))
print(data.get("version_name") or data.get("version", ""))
PY
)"
if [ "$got" != "$want" ]; then
  echo "::error::extension manifest version '$got' in $app does not match app version '$want'" >&2
  exit 1
fi
test -f "$app/Contents/Resources/extension/background.js" || { echo "::error::extension background.js missing from $app" >&2; exit 1; }
echo "Mac app extension ok: $manifest (version $got)"

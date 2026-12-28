#!/usr/bin/env bash
# Checks that the browser extension is wired into every package path and uses the
# app's version. Run in CI after scripts/build-extension.sh.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

[ -f extension/dist/manifest.json ] || { echo "::error::extension/dist/manifest.json missing; run scripts/build-extension.sh" >&2; exit 1; }

python3 - <<'PY'
import json
import re
import sys
from pathlib import Path

root = Path(".")
cargo = (root / "Cargo.toml").read_text()
m = re.search(r'\[workspace\.package\][\s\S]*?^version\s*=\s*"([^"]+)"', cargo, re.M)
assert m, "workspace version missing from Cargo.toml"
workspace_version = m.group(1)
manifest = json.loads((root / "extension/dist/manifest.json").read_text())
expected_numeric = re.split(r"[-+]", workspace_version, maxsplit=1)[0]
assert re.fullmatch(r"\d+(?:\.\d+){0,3}", expected_numeric), f"Cargo version {workspace_version} has no Chrome numeric version"
assert manifest.get("version") == expected_numeric, f"manifest version {manifest.get('version')} != Chrome version {expected_numeric}"
assert manifest.get("version_name") == workspace_version, f"manifest version_name {manifest.get('version_name')} != Cargo {workspace_version}"

package = json.loads((root / "extension/package.json").read_text())
assert "version" not in package, "extension/package.json must not carry its own version; the manifest takes Cargo.toml's"

conf = json.loads((root / "crates/app/tauri.extension.conf.json").read_text())
resources = conf.get("bundle", {}).get("resources", {})
assert any(key.endswith("extension/dist/") and value.rstrip("/") == "extension" for key, value in resources.items()), (
    f"tauri.extension.conf.json must map extension/dist/ to extension/: {resources}"
)

routes = [
    "scripts/linux/build-packages.sh",
    "scripts/linux/build-update-packages.sh",
    ".github/workflows/release-app.yml",
    ".github/workflows/ci.yml",
    ".github/workflows/platform-check.yml",
]
for path in routes:
    text = (root / path).read_text()
    assert "scripts/tauri-build.sh" in text, f"{path} does not build packages through scripts/tauri-build.sh"
    assert "ui/node_modules/.bin/tauri build" not in text, f"{path} still calls tauri build directly"

checks = {
    "scripts/test-installer.ps1": ['extension\\manifest.json', "NativeMessagingHosts"],
    "scripts/linux/test-package-container.sh": ["extension/manifest.json"],
    "scripts/check-mac-app.sh": ["Resources/extension/manifest.json"],
    ".github/workflows/ci.yml": ["scripts/check-mac-app.sh"],
    ".github/workflows/release-app.yml": ["scripts/check-mac-app.sh", "target/release/extension/manifest.json"],
    ".github/workflows/platform-check.yml": ["target/release/extension/manifest.json"],
}
for path, needles in checks.items():
    text = (root / path).read_text()
    for needle in needles:
        assert needle in text, f"{path} does not check for {needle}"

hook = (root / "crates/app/windows/nsis-hooks.nsh").read_text()
assert "NSIS_HOOK_POSTUNINSTALL" in hook
assert hook.count("NativeMessagingHosts\\io.github.edtechstack.paperwriter") >= 2
assert "io.github.edtechstack.paperwriter\\" in hook
assert "$UpdateMode <> 1" in hook, "an update must not remove the browser connection"
assert "StrCmpI" not in hook, "NSIS has no StrCmpI command; use StrCmp (case-insensitive)"
assert hook.count("StrCmp ") == 2, "both browser keys must check the data folder prefix"

linux = json.loads((root / "crates/app/tauri.linux.conf.json").read_text())
rpm = linux["bundle"]["linux"]["rpm"]
assert rpm.get("postRemoveScript") == "linux/rpm-post-remove.sh"
assert (root / "crates/app" / rpm["postRemoveScript"]).is_file()
print("packaging checks ok")
PY

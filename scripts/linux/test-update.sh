#!/usr/bin/env bash
# Real Linux update proof (Issue 9): the old package finds the signed update
# served from a local latest.json, picks its own package type, verifies the
# signature, installs, and the new version starts. Also: a cancelled password
# prompt (failing pkexec) brings the old version back; a wrong signature
# installs nothing.
#
#   scripts/linux/build-update-packages.sh .context/update-packages   (Linux box)
#   scripts/linux/test-update.sh .context/update-packages             (host with Docker)
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
pkgs="${1:-$root/.context/update-packages}"
pkgs="$(cd "$pkgs" && pwd)"
script="$root/scripts/linux/test-update-container.sh"
info="$pkgs/info.json"
[ -f "$info" ] || { echo "missing $info; run build-update-packages.sh first" >&2; exit 1; }
read -r old_version new_version pkg_arch < <(python3 - "$info" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
print(d["old_version"], d["new_version"], d["pkg_arch"])
PY
)
echo "update proof: old $old_version -> new $new_version ($pkg_arch)"
appimage_old="$(find "$pkgs/old" -maxdepth 1 -name "*_${pkg_arch}.AppImage" -print -quit)"
deb_old="$(find "$pkgs/old" -maxdepth 1 -name "*_${pkg_arch}.deb" -print -quit)"
rpm_old="$(find "$pkgs/old" -maxdepth 1 -name "*_${pkg_arch}.rpm" -print -quit)"
appimage_new="$(find "$pkgs/new" -maxdepth 1 -name "*_${pkg_arch}.AppImage" -print -quit)"
deb_new="$(find "$pkgs/new" -maxdepth 1 -name "*_${pkg_arch}.deb" -print -quit)"
rpm_new="$(find "$pkgs/new" -maxdepth 1 -name "*_${pkg_arch}.rpm" -print -quit)"
for f in "$appimage_old" "$deb_old" "$rpm_old" "$appimage_new" "$deb_new" "$rpm_new"; do
  [ -n "$f" ] || { echo "missing package file in $pkgs" >&2; exit 1; }
done

port="$(python3 - <<'PY'
import socket
s = socket.socket()
s.bind(("0.0.0.0", 0))
print(s.getsockname()[1])
s.close()
PY
)"
serve="$pkgs/serve"
rm -rf "$serve"
mkdir -p "$serve/good" "$serve/bad" "$serve/files"
cp "$appimage_new" "$deb_new" "$rpm_new" "$serve/files/"
cp "$pkgs"/new/*.sig "$serve/files/"
python3 - "$serve" "$port" "$new_version" "$pkg_arch" \
  "$(basename "$appimage_new")" "$(basename "$deb_new")" "$(basename "$rpm_new")" <<'PY'
import datetime, json, os, sys
serve, port, version, pkg_arch, appimage, deb, rpm = sys.argv[1:8]
arch = {"x64": "x86_64", "arm64": "aarch64"}[pkg_arch]
base = f"http://host.docker.internal:{port}/files"
files = {
    f"linux-{arch}-appimage": appimage,
    f"linux-{arch}-deb": deb,
    f"linux-{arch}-rpm": rpm,
    f"linux-{arch}": appimage,
}
platforms = {}
bad_platforms = {}
for key, name in files.items():
    sig = open(f"{serve}/files/{name}.sig").read().strip()
    platforms[key] = {"signature": sig, "url": f"{base}/{name}"}
    bad_platforms[key] = {"signature": "not-a-signature", "url": f"{base}/{name}"}
pub = datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
doc = {"version": version, "pub_date": pub, "platforms": platforms}
bad = {"version": version, "pub_date": pub, "platforms": bad_platforms}
json.dump(doc, open(f"{serve}/good/latest.json", "w"), indent=2)
json.dump(bad, open(f"{serve}/bad/latest.json", "w"), indent=2)
PY

python3 -m http.server "$port" --bind 0.0.0.0 --directory "$serve" > "$pkgs/http-server.log" 2>&1 &
server_pid=$!
trap 'kill "$server_pid" 2>/dev/null || true' EXIT
for _ in $(seq 1 50); do
  curl -fsS "http://127.0.0.1:$port/good/latest.json" >/dev/null 2>&1 && break
  sleep 0.1
done

run_case() {
  local image="$1" format="$2" case_name="$3" old_file new_file name
  case "$format" in
    deb) old_file="$deb_old"; new_file="$deb_new" ;;
    rpm) old_file="$rpm_old"; new_file="$rpm_new" ;;
    appimage) old_file="$appimage_old"; new_file="$appimage_new" ;;
  esac
  name="tw-int-upd-$(printf '%s-%s-%s' "$image" "$format" "$case_name" | tr -c 'a-zA-Z0-9-' '-' | cut -c1-60)"
  echo "== $image ($format, $case_name) =="
  docker run --rm --name "$name" \
    --add-host=host.docker.internal:host-gateway \
    -v "$pkgs:/pkgs:ro" -v "$script:/test.sh:ro" \
    -e FORMAT="$format" -e CASE="$case_name" \
    -e OLD_FILE="/pkgs/old/$(basename "$old_file")" \
    -e NEW_FILE="/pkgs/new/$(basename "$new_file")" \
    -e OLD_VERSION="$old_version" -e NEW_VERSION="$new_version" \
    -e ENDPOINT_GOOD="http://host.docker.internal:$port/good/latest.json" \
    -e ENDPOINT_BAD="http://host.docker.internal:$port/bad/latest.json" \
    "$image" bash /test.sh
}

deb_cases="${TW_UPDATE_DEB_CASES:-success cancel failed bad-sig}"
rpm_cases="${TW_UPDATE_RPM_CASES:-success cancel failed bad-sig}"
appimage_cases="${TW_UPDATE_APPIMAGE_CASES:-success bad-sig}"
for case_name in $deb_cases; do
  run_case ubuntu:24.04 deb "$case_name"
done
for case_name in $appimage_cases; do
  run_case ubuntu:24.04 appimage "$case_name"
done
for case_name in $rpm_cases; do
  run_case fedora:latest rpm "$case_name"
done
echo "all update container tests passed"

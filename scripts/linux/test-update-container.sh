#!/usr/bin/env bash
# Runs inside a plain container (Ubuntu 24.04 or Fedora) for the Linux update
# proof: install the old package, start it against the local latest.json, let
# the verified update install and the new version start. Invoked by
# scripts/linux/test-update.sh.
#
# Env: FORMAT (deb|rpm|appimage), OLD_FILE, NEW_FILE, OLD_VERSION, NEW_VERSION,
#      CASE (success|cancel|bad-sig), ENDPOINT_GOOD, ENDPOINT_BAD
set -euo pipefail
format="${FORMAT:?}"
old_file="${OLD_FILE:?}"
new_file="${NEW_FILE:?}"
old_version="${OLD_VERSION:?}"
new_version="${NEW_VERSION:?}"
case_name="${CASE:?}"
endpoint_good="${ENDPOINT_GOOD:?}"
endpoint_bad="${ENDPOINT_BAD:-}"
export XDG_RUNTIME_DIR=/tmp/xdg-runtime
mkdir -p "$XDG_RUNTIME_DIR" && chmod 700 "$XDG_RUNTIME_DIR"

os_id=""
[ -r /etc/os-release ] && . /etc/os-release && os_id="${ID:-}"
is_rpm=false
case "$os_id" in fedora|rhel|centos) is_rpm=true ;; esac

if [ "$is_rpm" = true ]; then
  dnf --disablerepo='updates*' install -y ca-certificates xorg-x11-server-Xvfb dbus-daemon >/dev/null
else
  apt-get update >/dev/null
  DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    ca-certificates xvfb xauth dbus-x11 >/dev/null
fi

if [ "$format" = appimage ]; then
  if [ "$is_rpm" = true ]; then
    dnf --disablerepo='updates*' install -y fuse-libs gtk3 mesa-libGL mesa-libEGL mesa-libgbm libdrm >/dev/null || true
  elif [ "$os_id" = ubuntu ] && [ "${VERSION_ID%%.*}" -ge 24 ]; then
    DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
      libfuse2t64 libgtk-3-0 libgl1 libegl1 libgles2 libgbm1 libdrm2 >/dev/null
  else
    DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
      libfuse2 libgtk-3-0 libgl1 libegl1 libgles2 libgbm1 libdrm2 >/dev/null
  fi
fi

# Persistent display and session bus: the restarted app must find both after
# the old process exits (on a real desktop they stay too).
Xvfb :99 -screen 0 1280x800x24 >/tmp/xvfb.log 2>&1 &
export DISPLAY=:99
bus_info="$(dbus-daemon --session --fork --print-address=1 --print-pid=1 2>/dev/null || true)"
if [ -n "$bus_info" ]; then
  export DBUS_SESSION_BUS_ADDRESS="$(printf '%s\n' "$bus_info" | sed -n 1p)"
fi
sleep 1

home="/tmp/tw-home-$case_name"
rm -rf "$home"
mkdir -p "$home"
export HOME="$home"
export XDG_DATA_HOME="$home/.local/share"
export XDG_CONFIG_HOME="$home/.config"
export XDG_STATE_HOME="$home/.local/state"
export XDG_CACHE_HOME="$home/.cache"
logdir="$XDG_STATE_HOME/paper-writer/logs"

case "$format" in
  deb)
    DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends "$old_file" >/dev/null
    app_cmd="paper-writer"
    ;;
  rpm)
    dnf --disablerepo='updates*' install -y "$old_file" >/dev/null
    app_cmd="paper-writer"
    ;;
  appimage)
    mkdir -p "$home/Applications"
    cp "$old_file" "$home/Applications/PaperWriter.AppImage"
    chmod +x "$home/Applications/PaperWriter.AppImage"
    app_cmd="$home/Applications/PaperWriter.AppImage"
    ;;
esac

package_version() {
  case "$format" in
    deb) dpkg-query -W -f '${Version}' paper-writer ;;
    rpm) rpm -q --qf '%{VERSION}-%{RELEASE}' paper-writer ;;
    appimage) sha256sum "$home/Applications/PaperWriter.AppImage" | cut -d' ' -f1 ;;
  esac
}
old_installed="$(package_version)"
echo "[$format/$case_name] old installed: $old_installed"

# Stand-in for the desktop password prompt (containers run as root).
install_pkexec() {
  local mode="$1"
  rm -f /usr/local/bin/pkexec
  case "$mode" in
    ok) printf '#!/bin/sh\nexec "$@"\n' > /usr/local/bin/pkexec ;;
    cancel) printf '#!/bin/sh\nexit 126\n' > /usr/local/bin/pkexec ;;
    fail) printf '#!/bin/sh\nexit 127\n' > /usr/local/bin/pkexec ;;
  esac
  chmod +x /usr/local/bin/pkexec
}
if [ "$format" != appimage ]; then
  case "$case_name" in
    cancel) install_pkexec cancel ;;
    failed) install_pkexec fail ;;
    *) install_pkexec ok ;;
  esac
fi

launch() {
  local endpoint="$1"
  rm -f /tmp/app.out
  if [ "$format" = appimage ]; then
    env TW_UPDATER_ENDPOINT="$endpoint" TW_UPDATER_AUTO_INSTALL=1 APPIMAGE_EXTRACT_AND_RUN=1 \
      "$app_cmd" > /tmp/app.out 2>&1 &
  else
    env TW_UPDATER_ENDPOINT="$endpoint" TW_UPDATER_AUTO_INSTALL=1 \
      "$app_cmd" > /tmp/app.out 2>&1 &
  fi
  launch_pid=$!
}
app_log() {
  find "$logdir" -name '*.log' -type f -exec cat {} + 2>/dev/null || true
}
startups() {
  app_log | grep 'startup: state ready' || true
}
updater_lines() {
  app_log | grep 'updater:' || true
}
wait_for() {
  local what="$1" secs="$2"
  local i=0
  while [ "$i" -lt "$secs" ]; do
    if eval "$3"; then return 0; fi
    sleep 1
    i=$((i + 1))
  done
  echo "timeout waiting for $what" >&2
  echo '--- log ---' >&2
  app_log | tail -60 >&2 || true
  echo '--- stdout ---' >&2
  cat /tmp/app.out >&2 || true
  return 1
}

case "$case_name" in
  success)
    launch "$endpoint_good"
    wait_for "new version startup" 90 'startups | grep -q "$new_version"'
    new_installed="$(package_version)"
    echo "[$format/success] new installed: $new_installed"
    if [ "$format" = appimage ]; then
      want="$(sha256sum "$new_file" | cut -d' ' -f1)"
      [ "$new_installed" = "$want" ] || { echo "AppImage was not replaced with the new file"; exit 1; }
    else
      [ "$new_installed" != "$old_installed" ] || { echo "package version did not change"; exit 1; }
    fi
    startups | grep -q "$old_version" || { echo "old version never started"; exit 1; }
    app_log | grep -q 'updater: update installed; restarting' || { echo "no installed log line"; exit 1; }
    echo "[$format/success] ok: old $old_version -> new $new_version"
    ;;
  cancel)
    launch "$endpoint_good"
    wait_for "old version back after closed prompt" 90 'test "$(startups | grep -c "$old_version")" -ge 2'
    startups | grep -q "$new_version" && { echo "new version started after closed prompt"; exit 1; }
    app_log | grep -q 'updater: the password prompt was closed' || { echo "no closed-prompt log line"; exit 1; }
    app_log | grep -q 'updater: update installed' && { echo "update reported installed"; exit 1; }
    [ ! -f "$XDG_DATA_HOME/paper-writer/update-failed" ] || { echo "closed prompt wrote update-failed"; exit 1; }
    now="$(package_version)"
    [ "$now" = "$old_installed" ] || { echo "package changed on closed prompt: $now"; exit 1; }
    echo "[$format/cancel] ok: old $old_version started again, nothing changed"
    ;;
  failed)
    launch "$endpoint_good"
    wait_for "failed install logged" 90 'app_log | grep -q "updater: install failed; offering the download"'
    wait_for "old version restarted after failed install" 90 'test "$(startups | grep -c "$old_version")" -ge 2'
    wait_for "next check shows Download" 90 'app_log | grep -q "updater: showing Download"'
    startups | grep -q "$new_version" && { echo "new version started after failed install"; exit 1; }
    app_log | grep -q 'updater: update installed' && { echo "update reported installed"; exit 1; }
    marker="$XDG_DATA_HOME/paper-writer/update-failed"
    [ -f "$marker" ] || { echo "update-failed marker missing"; exit 1; }
    [ "$(cat "$marker")" = "$new_version" ] || { echo "update-failed has $(cat "$marker")"; exit 1; }
    now="$(package_version)"
    [ "$now" = "$old_installed" ] || { echo "package changed after failed install: $now"; exit 1; }
    running=false
    for c in /proc/[0-9]*/comm; do
      [ "$(cat "$c" 2>/dev/null)" = paper-writer ] && running=true
    done
    [ "$running" = true ] || { echo "old app not running after failed install"; exit 1; }
    echo "[$format/failed] ok: failed install remembered, next check offers Download"
    ;;
  bad-sig)
    [ -n "$endpoint_bad" ] || { echo "ENDPOINT_BAD missing"; exit 1; }
    launch "$endpoint_bad"
    wait_for "signature failure" 90 'updater_lines | grep -qE "failed|did not finish"'
    sleep 2
    startups | grep -q "$new_version" && { echo "new version started with a bad signature"; exit 1; }
    now="$(package_version)"
    [ "$now" = "$old_installed" ] || { echo "package changed with a bad signature: $now"; exit 1; }
    app_log | grep -q 'updater: update installed' && { echo "update reported installed"; exit 1; }
    kill -0 "$launch_pid" 2>/dev/null || { echo "old app exited on a bad signature"; exit 1; }
    echo "[$format/bad-sig] ok: rejected, nothing installed, old $old_version stays"
    ;;
  *) echo "unknown CASE $case_name" >&2; exit 1 ;;
esac

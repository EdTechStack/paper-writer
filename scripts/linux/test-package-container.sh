#!/usr/bin/env bash
# Runs inside a plain Ubuntu, Debian or Fedora container: install the package,
# start it (--smoke and a snapshot under Xvfb), reinstall over it, uninstall.
# Projects and settings must stay. Invoked by scripts/linux/test-package.sh.
set -euo pipefail
format="${PKG_FORMAT:?}"
pkg="${PKG_FILE:?}"
export XDG_RUNTIME_DIR=/tmp/xdg-runtime
mkdir -p "$XDG_RUNTIME_DIR" && chmod 700 "$XDG_RUNTIME_DIR"

os_id=""; os_ver=""
[ -r /etc/os-release ] && . /etc/os-release && os_id="${ID:-}" && os_ver="${VERSION_ID:-}"
is_rpm=false
case "$os_id" in fedora|rhel|centos) is_rpm=true ;; esac

if [ "$is_rpm" = true ]; then
  dnf --disablerepo='updates*' install -y ca-certificates xorg-x11-server-Xvfb dbus-daemon desktop-file-utils appstream >/dev/null
else
  apt-get update >/dev/null
  DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    ca-certificates xvfb xauth dbus-x11 desktop-file-utils appstream >/dev/null
fi

# Where the app lives after install (for AppImage: a user folder, like a user would use).
app_cmd=""
appimage_dir=""
install_app() {
  case "$format" in
    deb)
      DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends "$pkg" >/dev/null
      app_cmd="paper-writer"
      ;;
    rpm)
      dnf --disablerepo='updates*' install -y "$pkg" >/dev/null
      app_cmd="paper-writer"
      ;;
    appimage)
      if [ "$is_rpm" = true ]; then
        dnf --disablerepo='updates*' install -y fuse-libs gtk3 mesa-libGL mesa-libEGL mesa-libgbm libdrm >/dev/null || true
      elif [ "$os_id" = ubuntu ] && [ "${os_ver%%.*}" -ge 24 ]; then
        # A desktop already has GTK, X11 and OpenGL; the bare container needs them too.
        DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends           libfuse2t64 libgtk-3-0 libgl1 libegl1 libgles2 libgbm1 libdrm2 >/dev/null
      else
        DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends           libfuse2 libgtk-3-0 libgl1 libegl1 libgles2 libgbm1 libdrm2 >/dev/null
      fi
      appimage_dir="$HOME/Applications"
      mkdir -p "$appimage_dir"
      cp "$pkg" "$appimage_dir/PaperWriter.AppImage"
      chmod +x "$appimage_dir/PaperWriter.AppImage"
      app_cmd="$appimage_dir/PaperWriter.AppImage"
      ;;
  esac
}
run_seq=0
run_app() {
  local out="$1"; shift
  run_seq=$((run_seq + 1))
  local demo="/tmp/tw-demo-pkg-$run_seq"
  rm -rf "$demo"
  if [ "$format" = appimage ]; then
    TW_DEMO_DIR="$demo" APPIMAGE_EXTRACT_AND_RUN=1 xvfb-run -a -s "-screen 0 1280x800x24" dbus-run-session -- "$app_cmd" "$@" >"$out" 2>&1
  else
    TW_DEMO_DIR="$demo" xvfb-run -a -s "-screen 0 1280x800x24" dbus-run-session -- "$app_cmd" "$@" >"$out" 2>&1
  fi
}

# The app writes to files, so a failed step has to show them.
trap 'code=$?; if [ "$code" -ne 0 ]; then for log in /tmp/smoke1.log /tmp/snap.log /tmp/smoke2.log; do [ ! -f "$log" ] || { echo "--- $log (exit $code)"; tail -n 80 "$log"; }; done; fi' EXIT

install_app

# Package metadata is valid and the engine is executable.
if [ "$format" != appimage ]; then
  test -x /usr/lib/paper-writer/tw-typst-engine
  test -f /usr/lib/paper-writer/libpdfium.so
  test -f /usr/lib/paper-writer/extension/manifest.json || { echo "missing /usr/lib/paper-writer/extension/manifest.json" >&2; exit 1; }
  desktop-file-validate /usr/share/applications/paper-writer.desktop
  appstreamcli validate --no-net /usr/share/metainfo/io.github.edtechstack.paperwriter.metainfo.xml
else
  # Inspect the AppImage's own tree (no FUSE needed for --appimage-extract).
  (cd /tmp && env -u APPIMAGE_EXTRACT_AND_RUN "$pkg" --appimage-extract >/dev/null)
  test -x /tmp/squashfs-root/usr/lib/paper-writer/tw-typst-engine
  test -f /tmp/squashfs-root/usr/lib/paper-writer/libpdfium.so
  test -f /tmp/squashfs-root/usr/lib/paper-writer/extension/manifest.json || { echo "missing extension/manifest.json in AppImage" >&2; exit 1; }
  test -f /tmp/squashfs-root/usr/share/applications/paper-writer.desktop
  desktop-file-validate /tmp/squashfs-root/usr/share/applications/paper-writer.desktop
  appstreamcli validate --no-net /tmp/squashfs-root/usr/share/metainfo/io.github.edtechstack.paperwriter.metainfo.xml
  rm -rf /tmp/squashfs-root
fi

# Sentinels that must survive reinstall and uninstall.
mkdir -p "$HOME/Thesis/keep-me" "$HOME/.local/share/paper-writer" "$HOME/.config/paper-writer"
echo keep > "$HOME/Thesis/keep-me/note.txt"
echo keep > "$HOME/.local/share/paper-writer/marker.txt"
echo keep > "$HOME/.config/paper-writer/marker.txt"

echo "[$format] first install + smoke"
run_app /tmp/smoke1.log --smoke
if grep -q 'skip write flow' /tmp/smoke1.log; then
  cat /tmp/smoke1.log
  echo "smoke skipped the Typst write flow" >&2
  exit 1
fi
grep -q 'smoke: ok  write_open + first compile' /tmp/smoke1.log
# Start the real window and take a snapshot under Xvfb (proves WebKit paints).
run_app /tmp/snap.log --demo --screen 00B --snapshot /tmp/00B.png
test -s /tmp/00B.png

echo "[$format] reinstall over it"
case "$format" in
  deb) DEBIAN_FRONTEND=noninteractive apt-get install -y --reinstall --no-install-recommends "$pkg" >/dev/null ;;
  rpm) rpm -U --replacepkgs --nosignature "$pkg" >/dev/null ;;
  appimage) cp "$pkg" "$appimage_dir/PaperWriter.AppImage" && chmod +x "$appimage_dir/PaperWriter.AppImage" ;;
esac
run_app /tmp/smoke2.log --smoke
grep -q 'smoke: ok  write_open + first compile' /tmp/smoke2.log

echo "[$format] uninstall"
case "$format" in
  deb) apt-get remove -y paper-writer >/dev/null ;;
  rpm) rpm -e paper-writer >/dev/null ;;
  appimage) rm -f "$appimage_dir/PaperWriter.AppImage" ;;
esac
if [ "$format" != appimage ]; then
  test ! -e /usr/bin/paper-writer
  test ! -e /usr/lib/paper-writer
  test ! -e /usr/share/applications/paper-writer.desktop
fi
test -f "$HOME/Thesis/keep-me/note.txt"
test -f "$HOME/.local/share/paper-writer/marker.txt"
test -f "$HOME/.config/paper-writer/marker.txt"
echo "[$format] ok: install, start, smoke, reinstall, uninstall; projects and settings stayed"

#!/usr/bin/env bash
# Install the system packages CI and local Linux builds need (scripts/linux/apt-*.txt).
# Same lists as scripts/linux/Dockerfile; run with sudo when not root.
set -euo pipefail
root="$(cd "$(dirname "$0")" && pwd)"
ver=""
[ -r /etc/os-release ] && ver="$(. /etc/os-release && echo "${VERSION_ID:-}")"
pkgs=()
for file in apt-build.txt apt-tools.txt; do
  while IFS= read -r pkg; do
    pkg="${pkg%%#*}"
    pkg="$(printf '%s' "$pkg" | tr -d '[:space:]')"
    [ -n "$pkg" ] || continue
    # Ubuntu 24.04 renamed libfuse2; 22.04 and Debian 12 still ship the old name.
    if [ "$pkg" = libfuse2t64 ] && [ -n "$ver" ] && [ "${ver%%.*}" -lt 24 ]; then
      pkg=libfuse2
    fi
    pkgs+=("$pkg")
  done < "$root/$file"
done
# Ubuntu 22.04 ships Python 3.10; build-dev.sh and make-manifest.py need 3.11+ (tomllib).
if [ -n "$ver" ] && [ "${ver%%.*}" -lt 24 ]; then
  pkgs+=(python3.11)
fi
sudo_cmd=""
[ "$(id -u)" -ne 0 ] && sudo_cmd="sudo"
$sudo_cmd apt-get update
DEBIAN_FRONTEND=noninteractive $sudo_cmd apt-get install -y --no-install-recommends "${pkgs[@]}"
# GitHub's runner images carry an old CA bundle; CTAN mirrors now use newer roots.
DEBIAN_FRONTEND=noninteractive $sudo_cmd apt-get install -y --only-upgrade ca-certificates
$sudo_cmd rm -rf /var/lib/apt/lists/*

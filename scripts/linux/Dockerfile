# Linux build and test box for a Mac (or any machine with Docker). Used by scripts/linux.sh.
# Same distribution as the owner's review VM; releases are built on Ubuntu 22.04 in CI.
FROM ubuntu:24.04

# Two layers, so that a changed tool list does not fetch WebKit again.
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    build-essential ca-certificates curl file git perl pkg-config python3 unzip xz-utils zstd \
    libgtk-3-dev librsvg2-dev libsoup-3.0-dev libwebkit2gtk-4.1-dev libxdo-dev libssl-dev \
  && rm -rf /var/lib/apt/lists/*
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    appstream desktop-file-utils libfuse2t64 patchelf rpm squashfs-tools xdg-utils \
    dbus dbus-x11 dbus-user-session gnome-keyring libsecret-tools \
    gstreamer1.0-plugins-base imagemagick mesa-utils openbox weston wl-clipboard x11-utils xauth xclip xdotool xvfb \
  && rm -rf /var/lib/apt/lists/*

ENV RUSTUP_HOME=/opt/rustup CARGO_HOME=/cargo PATH=/opt/cargo/bin:/opt/node/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
ARG RUST=1.99.1
RUN curl -sSf https://sh.rustup.rs | CARGO_HOME=/opt/cargo sh -s -- -y --no-modify-path --profile minimal \
    --default-toolchain "$RUST" -c rustfmt -c clippy

ARG NODE=24
RUN arch="$(uname -m | sed 's/aarch64/arm64/; s/x86_64/x64/')" \
  && file="$(curl -sSf "https://nodejs.org/dist/latest-v$NODE.x/SHASUMS256.txt" | grep "linux-$arch.tar.xz" | awk '{print $2}')" \
  && mkdir -p /opt/node && curl -sSf "https://nodejs.org/dist/latest-v$NODE.x/$file" | tar -xJ --strip-components=1 -C /opt/node \
  && npm install -g pnpm@12

# A normal user: GNOME Keyring, D-Bus and the Trash behave differently for root.
RUN userdel -r ubuntu 2>/dev/null || true; useradd -m -u 1000 dev \
  && mkdir -p /cargo /target /pnpm /run/user/1000 && chown dev:dev /cargo /target /pnpm /run/user/1000 && chmod 700 /run/user/1000
USER dev
ENV XDG_RUNTIME_DIR=/run/user/1000 LANG=C.UTF-8 \
    CARGO_TARGET_DIR=/target CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 \
    pnpm_config_store_dir=/pnpm APPIMAGE_EXTRACT_AND_RUN=1
RUN git config --global --add safe.directory '*'

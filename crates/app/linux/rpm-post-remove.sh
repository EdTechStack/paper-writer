#!/bin/sh
# Tauri's RPM lists the browser extension files but not their directories, so rpm -e
# removes the files and leaves empty folders under /usr/lib/paper-writer. Remove them
# when they are empty; during an upgrade new files keep the folders alive.
rmdir /usr/lib/paper-writer/extension/assets 2>/dev/null || true
rmdir /usr/lib/paper-writer/extension/icons 2>/dev/null || true
rmdir /usr/lib/paper-writer/extension/fonts 2>/dev/null || true
rmdir /usr/lib/paper-writer/extension 2>/dev/null || true
rmdir /usr/lib/paper-writer 2>/dev/null || true

# Issue 9: Linux

> Read `00-overview.md` first. Requires Issue 8 (Windows) merged: the cross-platform seams (paths, chrome,
> shortcut formatter, app menu button, scheme URLs, `xtask` scripts, CI matrix, snapshot runner) and the public
> release pipeline (Issue 7) exist and are reused here. Added 2026-12-05 (owner). Ends with a public Linux
> release (§6).
> Design first: only if the Linux chrome differs from the approved Windows chrome (§2).

## Goal (plain words)
A student on Ubuntu or Fedora downloads Paper Writer as an AppImage, `.deb` or `.rpm`, starts it, and gets the
same app as on Mac and Windows: Typst and LaTeX, research, history, GitHub backup, export, updates. It respects
the desktop it runs on (GNOME or KDE, Wayland or X11) and never needs the terminal.

## Owner decisions to confirm at gate 1 (recommendation first)
> Decided 2026-12-24, see `09-agent-brief.md`. Different from the table: deb and rpm update in place too; tested on Ubuntu
> 24.04, 26.04 and Fedora, x86_64 and aarch64 (built on 22.04); this run ends before the public release.

| # | Decision | Recommendation | Why / alternatives |
|---|---|---|---|
| L1 | Download formats | **AppImage** (runs everywhere, auto-updates) + **`.deb`** (Ubuntu/Debian) + **`.rpm`** (Fedora/openSUSE). Flatpak/Flathub later. | Tauri builds all three; its updater supports AppImage. Flatpak's sandbox fights with git, TeX, Zotero and `~/Thesis` access and needs its own review. |
| L2 | Supported systems | Ubuntu 24.04 LTS and 22.04 LTS, Debian 12+, Fedora (current), on GNOME and KDE Plasma, Wayland and X11. x86_64 first; aarch64 if the CI runner exists. | Covers most students; glibc baseline = Ubuntu 22.04 (build there). |
| L3 | Window buttons | Same custom chrome as Windows, but following the desktop's own button layout (GNOME: only close, on the right by default; KDE: minimize/maximize/close) read from `gtk-decoration-layout`. | Looks native on both desktops without two designs. |
| L4 | No keyring available (some minimal desktops) | GitHub sign-in works for the session; a quiet notice says it will not be remembered and how to fix it (install GNOME Keyring / KWallet). Never store tokens in a plain file. | Security over convenience. |
| L5 | How do agents and the owner test? | CI (Ubuntu runner, Xvfb; free since the repo is public) builds, tests, runs `--smoke` and snapshots; agents can also build and snapshot locally in a Linux VM on the Mac (OrbStack/UTM, aarch64). The owner reviews in a Ubuntu 24.04 VM (UTM/Parallels, aarch64 build, or x86_64 under emulation) and optionally a Fedora KDE VM. | Same loop as Issue 8. |

---

## 1. Build & CI
- [ ] Add `ubuntu-22.04` (x86_64) and, if available, `ubuntu-24.04-arm` to the CI matrix: clippy, tests, release
      build, `--smoke` under `xvfb-run` (Typst + LaTeX), packaging (AppImage, deb, rpm).
- [ ] `platform-check.yml` gets the Linux job (label `linux`): snapshots of every deep link via the Issue 8
      snapshot runner, uploaded as `screens-linux-<arch>.zip`.
- [ ] System dependencies documented and installed in CI: `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`,
      `libayatana-appindicator3-dev` (only if used), `librsvg2-dev`, `libsoup-3.0-dev`, `patchelf`, `libsecret-1-dev`.
- [ ] `keyring` gets its Linux backend feature (Secret Service; e.g. `linux-native-sync-persistent` or
      `sync-secret-service` with `crypto-rust`), chosen so no extra system library is required at runtime beyond
      a running Secret Service.

## 2. Window chrome & desktop integration
- [ ] Frameless window with the Issue 8 caption buttons, arranged per `gtk-decoration-layout` (L3); drag regions,
      double-click maximize, edge resize on Wayland and X11 (frameless GTK windows need explicit resize borders:
      verify), window shadows/rounded corners where the compositor provides them.
- [ ] If the result looks wrong on GNOME or KDE, the design agent makes one Linux chrome artboard (00B) for owner
      approval; otherwise no Paper work.
- [ ] Wayland: windows cannot read or set their global position, so the preview/notes window frame restore
      (`.thesis/ui.json`) keeps size only and lets the compositor place the window; no errors in the log.
- [ ] Desktop entry (`.desktop`: name, icon, categories `Office;Education;`, `StartupWMClass`), hicolor icons
      (16–512 PNG + SVG) from `cargo xtask icons`, AppStream metainfo (`io.github.edtechstack.paperwriter.metainfo.xml`)
      so software centres show a description and screenshots.
- [ ] Single instance (D-Bus name, `crates/app/src/single_instance.rs`).
- [ ] App menu button + shortcuts exactly as on Windows (Ctrl, AltGr-safe); no global menu bar integration.
- [ ] HiDPI: integer and fractional scaling (GNOME 125/150 %, KDE): crisp tiles, previews, hairlines (same checks
      as Issue 8 §3).

## 3. Webview (WebKitGTK) differences
- [ ] Custom URI schemes use `scheme://` like macOS (verify with the `schemeUrl` helper from Issue 8).
- [ ] Verify `backdrop-filter` glass, CSS `zoom`, `content-visibility`, Motion springs, `img.decode()` and the
      PDF/preview pipelines on WebKitGTK 2.4x; fall back via tokens (solid glass, as for reduced transparency) where
      a feature is missing or slow.
- [ ] GPU/driver problems: WebKitGTK's DMA-BUF renderer shows blank or flickering windows on some NVIDIA and VM
      setups. Detect the known cases at startup and set `WEBKIT_DISABLE_DMABUF_RENDERER=1` (or
      `WEBKIT_DISABLE_COMPOSITING_MODE=1` as a last resort) before the webview starts; log what was chosen;
      "Settings › Advanced › Use safe graphics mode" toggles it manually.
- [ ] Scrolling: kinetic touchpad scrolling and pinch zoom in Reader and Preview on Wayland and X11.
- [ ] Fonts: bundled UI fonts are used; check fontconfig hinting/antialiasing makes DM Sans 510/590 look right.
- [ ] Performance: WebKitGTK is slower than WKWebView/WebView2. Measure every overview §9 budget (+ LaTeX budget);
      fix hot spots (layer count, blur radius, large SVGs) before asking for exceptions.

## 4. Platform services (Rust; extend `core::paths` and the Issue 8 tables)
| Concern | Linux |
|---|---|
| App data | `$XDG_DATA_HOME/paper-writer` (default `~/.local/share/paper-writer`); settings in `$XDG_CONFIG_HOME/paper-writer`; caches in `$XDG_CACHE_HOME/paper-writer` |
| Logs | `$XDG_STATE_HOME/paper-writer/logs` (default `~/.local/state/…`) |
| Default projects folder | `~/Thesis` (warn inside Dropbox/Nextcloud/Insync folders, as on Windows) |
| Secrets | Secret Service (GNOME Keyring, KWallet ≥ 6 via its Secret Service API); L4 fallback |
| Reveal | D-Bus `org.freedesktop.FileManager1.ShowItems`, fallback `xdg-open` on the parent folder |
| Quick Look | hidden (as on Windows); "Open with default app" via `xdg-open` |
| Trash | freedesktop trash (`trash` crate) |
| Zotero | `~/Zotero/zotero.sqlite` + `prefs.js` data dir; Flatpak Zotero: `~/.var/app/org.zotero.Zotero/…` |
| Child processes | process group + `PR_SET_PDEATHSIG` so engine/TeX die with the app |
| PDFium | `libpdfium.so` (bblanchon linux-x64 / linux-arm64) next to the binary / in the AppImage, `RPATH` set |
| File watching | inotify (`notify`); watch limit (`fs.inotify.max_user_watches`) exhausted → polling fallback + a clear note |
- [ ] Filenames: Linux is case-sensitive. Cite-key files, chapter files and includes must keep their exact case;
      a project created on macOS/Windows with case mismatches between `\include{Chapter1}` and `chapter1.tex`
      shows a quick fix instead of a silent failure.

## 5. Engines & components on Linux
- [ ] Typst engine component for `x86_64-unknown-linux-gnu` (+ `aarch64`), built on the glibc baseline.
- [ ] TeX component (Issue 6) Linux builds; `tlmgr` needs Perl: present on all L2 systems, else a clear message.
      Own-installation detection: `/usr/local/texlive/<year>/bin/<arch>`, distro TeX Live in `/usr/bin` (distro
      TeX Live has `tlmgr` disabled: missing packages show the distro package name hint, e.g. `texlive-science`).
- [ ] AppImage: engine/TeX components still download into the XDG data dir, never into the read-only image.

## 6. Packaging & updates
- [ ] AppImage (updatable via Tauri updater; `latest.json` gains `linux-x86_64`/`linux-aarch64`), `.deb` with
      correct `Depends` (`libwebkit2gtk-4.1-0`, `libgtk-3-0`, …), `.rpm` with `Requires`. deb/rpm users see
      "Update available · Download" (opens the release page) instead of an in-place update.
- [ ] Sizes reported (AppImage ≤ 100 MB, since it carries its own WebKitGTK; deb/rpm ≤ 25 MB, they use the
      system's).
- [ ] Install/uninstall leaves projects untouched.
- [ ] `release-app.yml` matrix gains the Linux rows (AppImage, deb, rpm; x86_64 + aarch64 if available), updater
      artifacts for AppImage, `latest.json` entries, `SHA256SUMS` + attestations, release notes with the Linux steps.
- [ ] README "Download" gets the Linux buttons and steps; `CONTRIBUTING.md` Linux dev setup; user docs Linux
      troubleshooting (safe graphics mode, keyring, logs); announcement in Discussions.

## Acceptance criteria
- [ ] Owner approved plan (gate 1), chrome (gate 2, only if §2 needed a design), and the app in a Ubuntu 24.04 VM
      (gate 3).
- [ ] CI green on macOS, Windows and Linux; Linux snapshots of every deep link reviewed, differences listed.
- [ ] Fresh Ubuntu 24.04 (GNOME, Wayland) and Fedora KDE (or Kubuntu, X11): install each format → onboarding →
      GitHub → Typst + LaTeX project → research flow → milestone → backup → export PDF/A → AppImage auto-update.
- [ ] A project round-trips Mac ⇄ Linux ⇄ Windows via GitHub with no path, case or line-ending diffs.
- [ ] Budgets measured; exceptions owner-approved; no `LATER(issue-9)` markers left.
- [ ] Linux release published from one tag; AppImage auto-update between two test releases works.

## Non-goals
Flatpak/Flathub and Snap (possible later issue), distro repositories (PPA/COPR), BSDs, ChromeOS, 32-bit, musl
builds, dark mode, system tray.

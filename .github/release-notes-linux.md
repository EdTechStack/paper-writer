## Install on Linux

Choose the file for your system:

1. **Ubuntu and Debian:** download the `.deb` (recommended on Ubuntu) and open it in your software
   app, or run `sudo apt install ./PaperWriter_*.deb`.
2. **Fedora:** download the `.rpm` and open it in your software app, or run
   `sudo dnf install ./PaperWriter_*.rpm`.
3. **Any Linux system:** download the `.AppImage`, make it executable (`chmod +x PaperWriter_*.AppImage`)
   and double-click it. On Ubuntu 24.04 and later install `libfuse2t64` first
   (`sudo apt install libfuse2t64`); on Ubuntu 22.04 and Debian 12 install `libfuse2`
   (`sudo apt install libfuse2`).

Later versions install in place from **Settings › General**; the `.deb` and `.rpm` ask for your
password with the system's own prompt. If sign-in is not remembered, install GNOME Keyring or KWallet; see the user
guide page **Keyring on Linux**.

Uninstall with `sudo apt remove paper-writer`, `sudo dnf remove paper-writer`, or by deleting the
AppImage. Your projects stay in `~/Thesis`; settings are in `~/.config/paper-writer`,
components in `~/.local/share/paper-writer` and logs in `~/.local/state/paper-writer`.

Needs Ubuntu 24.04 or later, Debian 12 or Fedora, on x64 or ARM64.

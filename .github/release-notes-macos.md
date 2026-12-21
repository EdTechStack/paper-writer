## Install on macOS

Paper Writer is signed ad-hoc, not notarized by Apple. macOS asks once before it
opens the first time.

1. Download the `.dmg`, open it and drag **Paper Writer** to **Applications**.
2. Open **Paper Writer** from Applications. macOS blocks it the first time.
3. Open **System Settings › Privacy & Security**, scroll down and click
   **Open Anyway** next to Paper Writer. Confirm with Touch ID or your password.

After that the app opens normally, and later versions install through the
built-in updater.

*Screenshot for step 3: System Settings › Privacy & Security with the Open Anyway button.*

## Requirements and verification

- macOS 14 or later, Apple silicon or Intel.
- Every download is covered by `SHA256SUMS` and a GitHub build-provenance
  attestation. Verify with:
  `gh attestation verify <file> --repo EdTechStack/paper-writer`
- No telemetry. Nothing leaves your computer except what you choose to back up.

Questions and bug reports: https://github.com/EdTechStack/paper-writer/discussions

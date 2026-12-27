# Security Policy

## Supported versions

Paper Writer is a desktop app; each release replaces the previous one through the
built-in updater. Only the latest published release is supported.

| Version | Supported |
| --- | --- |
| Latest release | Yes |
| Older releases | No, update first |

## Report a vulnerability privately

Do **not** open a public issue, Discussion or pull request for a security
problem.

Use GitHub's private vulnerability reporting:

<https://github.com/EdTechStack/paper-writer/security/advisories/new>

That form is private between you and the maintainers. Include:

- what the problem is and who could exploit it;
- steps to reproduce, or a small proof of concept;
- the Paper Writer version (About window) and macOS version;
- any relevant log lines, with personal paths and tokens removed.

There is no security email address. Do not send secrets or private keys in any
report.

## What counts as a security issue

- Reading or writing files outside the project folder without the user's action.
- Leaking GitHub tokens, project content or telemetry data.
- Installing an unsigned or tampered component or update.
- Running untrusted LaTeX or Typst code with access to the user's account.
- A link, import or preview that executes code.

## Browser helper

The browser extension talks to Paper Writer only through the browser's native
messaging: the helper is the app's own binary in a second role. It accepts only
the extension's ids, reads length-prefixed JSON with limits on message size, text
length and PDF size (200 MB), checks that a PDF starts with `%PDF-`, and writes
only under the app's `browser` data folder. It opens no port, no database and no
window. The app does not trust those files either: the project must exist, names
are never paths, and imports use the same checks as Add Paper.

## What we do

We aim to acknowledge a report within a few days, agree on a fix timeline, and
credit reporters in the advisory unless they prefer to stay anonymous. We do not
run a paid bug bounty.

Please give us time to ship a fix before you publish details.

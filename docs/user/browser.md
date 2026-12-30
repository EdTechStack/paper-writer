---
title: "Save papers from your browser"
description: "Save a paper you are looking at in Chrome, Edge or Search with one click, with its PDF and BibTeX."
readingTime: 5
---

# Save papers from your browser

Paper Writer can save the paper you are looking at straight from your browser. The browser extension follows the page. Click the Paper Writer icon to save the paper with its PDF and BibTeX.

It works with **Chrome** and **Edge** on macOS, Windows and Linux, and with **Search** on macOS.

## Set up Chrome or Edge

In Paper Writer, open **Settings › Citations & library** and click **Connect** next to Chrome or Edge. Paper Writer opens a sheet with three steps.

1. **Open the extensions page.** Paste `chrome://extensions` (Chrome) or `edge://extensions` (Edge) into the browser's address bar.
2. **Switch on Developer mode.** Chrome and Edge need this for extensions that do not come from their store.
3. **Drag this folder onto the page.** Click **Show in Finder** (Explorer on Windows, Files on Linux) and drag the folder **Paper Writer for Chrome** or **Paper Writer for Edge** onto the page.

Wait for "Chrome is connected" or "Edge is connected" in Paper Writer. Pin the Paper Writer icon to the toolbar. Then open any paper page and click the icon.

## Set up Search (macOS only)

In Paper Writer, click **Connect** next to Search. The sheet has three steps for Search:

1. **Open Search's settings, then Extensions.**
2. **Click Load Unpacked.** In Paper Writer, click **Show in Finder**.
3. **Choose this folder.** Drag **Paper Writer for Search** into the window that opened, then click **Load Extension**.

Leave the folder where Paper Writer made it. A copy in another place works too, but it does not get updates.

Search reads Chromium's helper folder. Paper Writer writes the registration for Search there.

## Save a paper

Open a paper in the browser and click the Paper Writer icon. The panel opens and saves the paper at once. Press **Undo** if it was the wrong one.

- While the panel is open, it follows the page by itself. It only shows what it found; click the icon or **Save this paper** to save.
- New papers go to **To Read**. The panel shows the project. Choose another project in the panel to move the paper there.
- If the PDF is missing, open the PDF in the browser. It is added to the paper you just looked at. You can also drop the PDF into the panel.
- If the BibTeX is missing, paste BibTeX, a DOI or a title into the panel. Some PDFs only tell their title; the panel then says "Saved without BibTeX".
- An opened PDF joins the paper you just looked at. If that paper is already in your library, its PDF is added at once.
- If Paper Writer is closed, the paper waits and is added when Paper Writer opens next, exactly once.
- A paper that is already in your library is not added twice. Its missing PDF can still be added.
- **Show in Paper Writer** opens the paper in the Library.

## Which websites work?

These results come from our tests on 2026-12-26 and 2026-12-27. Publishers change their pages.

| Website | BibTeX | PDF |
|---|---|---|
| arXiv, ACL, PLOS, bioRxiv, Frontiers | Yes | Yes |
| ACM, IEEE | Yes | Yes |
| NeurIPS | Title and authors only (no DOI on the page) | Yes |
| MDPI | Yes | Open the PDF in the browser |
| Taylor & Francis | Yes | No for the paper we tried (it is sold there) |
| Wiley | Yes | Refused in our test, also with access to all websites |
| Elsevier (ScienceDirect), Oxford, Springer, Nature | Not tested | Not tested |

Our test browser met a robot check or a 503 on Elsevier, Oxford, Springer and Nature, so we have no result for them. On ScienceDirect, open the PDF in its own tab; it joins the paper you just looked at.

Some publishers only give the PDF when you open it. Open the PDF in the browser and it is added by itself. If a page gives no PDF, drop the PDF into the panel. If a page gives no BibTeX, paste BibTeX, a DOI or a title.

Brave and other Chrome-based browsers are not promised. Snap and Flatpak browsers do not work: they cannot start Paper Writer's helper or open the extension folder. Safari and Firefox are not supported yet.

## Updates

Keep Paper Writer up to date. Each app update brings the matching extension. When Paper Writer starts, it replaces its copy in the data folder. The extension reloads itself; if the browser asks, restart the browser.

## Disconnect

In Paper Writer, open **Settings › Citations & library**, open the menu next to the browser and choose **Disconnect**. Then remove **Paper Writer** on the browser's extensions page (`chrome://extensions`, `edge://extensions`, or Search's Extensions).

If you uninstalled Paper Writer before disconnecting, the leftover registration file does no harm: the browser just finds no program. To remove it yourself:

- **macOS:** delete `~/Library/Application Support/Google/Chrome/NativeMessagingHosts/io.github.edtechstack.paperwriter.json` and `~/Library/Application Support/Microsoft Edge/NativeMessagingHosts/io.github.edtechstack.paperwriter.json`. For Search also delete `~/Library/Application Support/Chromium/NativeMessagingHosts/io.github.edtechstack.paperwriter.json`.
- **Linux (`.deb`, `.rpm` and AppImage):** delete `~/.config/google-chrome/NativeMessagingHosts/io.github.edtechstack.paperwriter.json` and `~/.config/microsoft-edge/NativeMessagingHosts/io.github.edtechstack.paperwriter.json`. The copied extension is under `~/.local/share/paper-writer/browser/extension/`.
- **Windows:** the uninstaller removes the registry keys `HKCU\Software\Google\Chrome\NativeMessagingHosts\io.github.edtechstack.paperwriter` and `HKCU\Software\Microsoft\Edge\NativeMessagingHosts\io.github.edtechstack.paperwriter` when they point into Paper Writer's data folder, together with the copied extension.

## Privacy

The extension reads the page only while the panel is open. It hands papers only to the Paper Writer app on this computer. There is no Paper Writer server, no account and no statistics.

Paper Writer's own lookups (Crossref, arXiv, Unpaywall and Semantic Scholar) work as before and follow your settings. See the [FAQ](faq.md) for what leaves your computer.

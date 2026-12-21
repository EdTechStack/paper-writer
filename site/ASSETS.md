# Site image sources

Every image on the site is ours: generated for this site (Paper file "Thesis App", page
"Landing Page") or a screenshot of the app with the fictional demo data. Originals stay out of git;
committed files are WebP at 2× display size (sharp, quality 85).

| File | Source node | How made |
|---|---|---|
| `tech/github-photo.webp` | tech grid photo (a2VM8) | export of the Paper image fill, resized |
| `tech/hero-photo.webp` | tech grid photo (a2VM8) | export of the Paper image fill, resized |
| `tech/latex-photo.webp` | tech grid photo (a2VM8) | export of the Paper image fill, resized |
| `tech/typst-photo.webp` | tech grid photo (a2VM8) | export of the Paper image fill, resized |
| `tech/zotero-photo.webp` | tech grid photo (a2VM8) | export of the Paper image fill, resized |
| `highlights/hl1-window.webp` | Card 1 window crop (a2X9Z) | `@2x` design render, resized to 2200×1120 |
| `highlights/hl2-window.webp` | Card 2 window crop (a2XJL) | `@2x` design render, resized to 2200×1120 |
| `highlights/hl3-window.webp` | Card 3 window crop (a2XP3) | `@2x` design render, resized to 2200×1120 |
| `highlights/hl4-window.webp` | Card 4 window crop (a2XW5) | `@2x` design render, resized to 2304×1120 |
| `highlights/hl5-back-window.webp` | Card 5 back window crop (a2Y48) | `@2x` design render, resized to 2304×1120 |
| `highlights/hl5-front-notes.webp` | Card 5 front Notes window (a2YC2) | `@2x` design render, resized to 1000×720 |
| `highlights/hl6-window.webp` | Card 6 window crop (a2YFQ) | `@2x` design render, resized to 2304×1120 |
| `highlights/hl7-window.webp` | Card 7 window crop (a2YR6) | `@2x` design render, resized to 2208×1120 |
| `docs/editor.webp` (in `docs/user/images/`) | Docs figure screenshot (a2VAN) | design export `screenshot-a2VAN.png`, resized 2432×1488 → 1304×798 WebP q85 |
| `hero/hero-menubar.webp` | macOS menu bar with the notch above the hero video, Mac laptop only (a2UDH) | top 1654×28 strip of the `hero-screen@2x` design render |
| `hero/hero-screen-video-first.webp` | Poster for the hero video (all laptops) | first frame of `public/media/hero/hero-screen.mp4`, WebP q82 1654×972 |
| `hero/laptop-mac.webp` | MacBook (a2UUG) | export of the Paper image fill, resized to 2400×1934 |
| `hero/laptop-windows.webp` | Windows laptop (a2WB2) | export of the Paper image fill (1120 px source, upscaled to 2400×1934) |
| `hero/laptop-linux.webp` | Linux laptop (a2WB6) | export of the Paper image fill (1120 px source, upscaled to 2400×1934) |
| `tiles/{research,notes,writing,history}.webp` | tile photos (a2VCU) | export of the Paper image fills, cover crop 1404×1200 |
| `tiles/research-window.webp` | Research sheet window (a2VFC) | design render, resized to 2192×1342 |
| `tiles/notes-window.webp` | Notes sheet window (a2VG1) | design render, resized to 2192×1342 |
| `tiles/writing-window.webp` | Writing sheet window (a2VAN) | design export `screenshot-a2VAN.png`, resized to 2192×1342 |
| `tiles/history-window.webp` | History sheet window (a2VKR) | design render, resized to 2192×1342 |
| `public/media/features/{research,notes,writing,exports,history}.mp4` | owner's feature animations v2 (`Anim_Feature_{Papers,Notes,Writing,Export,History}.webm`, AV1 754×526) | top extended by 146 px from a blurred average of the top rows (fills the 460×410 menu stage), H.264 CRF 20, faststart, no audio |
| `public/media/features/<id>-{first,last}.webp` | first / last frame of those videos | posters (first) and reduced-motion stills (last), WebP q85 754×672 |
| `public/media/hero/hero-screen.mp4` | owner's screen recording (`Screen Recording 2026-12-17 at 15.53.59.webm`, AV1 1920×1080 SAR 1721:1920, 98.8 s) | square pixels 1721×1080, sides extended by edge smear to the Mac screen area below the menu bar (1654×972), sped up 1.5× (65.9 s), 30 fps, H.264 CRF 24 `-tune animation`, faststart, no audio, 2.8 MB |

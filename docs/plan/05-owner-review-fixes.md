# Issue 5: owner review fixes (2026-11-25)

Owner tried the merged Issue 5 build (lead `baghdad/orchestrate-issue-05`) on an **ABC-QWERTZ** keyboard.

1. **Keyboard Shortcuts sheet does not open.** ⇧⌘/ cannot be typed on QWERTZ (the shell matches physical
   `code: "Slash"`, which is "-" there; ⇧⌘? is reserved by the macOS Help menu search). Owner decision: **⌥⌘K**,
   and "Keyboard Shortcuts" must show up in ⌘K search. Every shortcut in the sheet must be typeable on ABC-QWERTZ
   and on US (prefer matching the produced character over the physical code where the two layouts differ).
2. **⌥⌘P clash.** Perf HUD (dev) and "Open Preview in New Window" both use ⌥⌘P. Perf HUD moves to ⌃⌥⌘P.
3. **Pinch zoom freezes** sometimes (trackpad pinch) in both the Typst preview (also the preview window) and the
   paper reader: the zoom gets stuck for a moment, feels unsmooth.
4. **Back from a paper reloads everything.** Library → open paper → toolbar back (or ⌘[): Library, Reading and Notes
   show loading states again; Notes briefly showed no notes at all. Data already loaded must stay on screen; a
   refetch may update it quietly; an empty state must never show while data is loading.

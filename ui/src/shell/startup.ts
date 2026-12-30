/**
 * Feature registration after the first paint (Issue 5 perf): the shell (window,
 * sidebar, toolbar) paints without the views/sheets/commands of the area
 * features. Their modules register views, overlays, screens and actions; `boot`
 * waits for this promise before it resolves a route.
 */
let features: Promise<unknown> | null = null;

/** Resolves after one committed frame (rAF, then a task so the paint wins). */
const painted = new Promise<void>((resolve) => {
  let done = false;
  const finish = () => {
    if (done) return;
    done = true;
    resolve();
  };
  if (typeof requestAnimationFrame === "undefined") {
    finish();
    return;
  }
  requestAnimationFrame(() => setTimeout(finish, 0));
  // WebKit pauses rAF while the window is occluded or the display sleeps; the
  // feature modules must still register before a deep link resolves.
  setTimeout(finish, 100);
});

/** After the first paint: safe to evaluate feature modules without blocking it. */
export function afterFirstPaint(): Promise<void> {
  return painted;
}

export function featuresReady(): Promise<unknown> {
  if (features) return features;
  features = painted.then(() =>
    Promise.all([
      import("~/features/settings"),
      import("~/features/shortcuts"),
      import("~/features/palette"),
      import("~/features/onboarding"),
      import("~/features/recovery"),
      import("~/features/projects"),
      import("~/features/templates"),
      import("~/features/export"),
      import("~/features/history"),
      import("~/features/blocks/BlockSheetScreens"),
      import("~/features/write"),
      import("~/features/folder"),
      import("~/features/preview/register"),
      import("~/features/frontmatter"),
      import("~/features/browser"),
      import("~/features/library"),
      import("~/features/citations"),
      import("~/features/reader"),
      import("~/features/reading"),
      import("~/features/notes"),
      import("~/features/about"),
      // Dev perf tooling (`--perf-script` screens, Perf HUD ⌃⌥⌘P, idle preload); inert in release.
      import("~/dev/install"),
    ]),
  );
  return features;
}

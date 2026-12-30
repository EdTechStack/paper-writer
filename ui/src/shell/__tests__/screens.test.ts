/**
 * Screen-harness contract (Issue 5 §1.1): every artboard in
 * `scripts/screens/artboards.tsv` must have a deterministic deep link, unless
 * it is listed as pending in `scripts/screens/pending.txt`. Also covers the
 * `--screen` animation freeze (spinners + caret blink must render one frame).
 */
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { screenCodes, freezeInfiniteAnimations } from "../screens";
import { registerShellScreens } from "../devScreens";
import { registerOnboardingScreens } from "~/features/onboarding/screens";
import { registerWriteScreens } from "~/features/write/screens";
import { registerNotesScreens } from "~/features/notes/screens";
import { registerPreviewScreens } from "~/features/preview/screens";
import { registerFolderScreens } from "~/features/folder/screens";

// Features register their screens on import (same modules `main.tsx` loads).
import "~/features/reader/screens";
import "~/features/reader/e2e";
import "~/features/reading";
import "~/features/settings";
import "~/features/shortcuts";
import "~/features/launch";
import "~/features/projects";
import "~/features/recovery";
import "~/features/frontmatter";
import "~/features/browser/screens";
import "~/features/library/screens";
import "~/features/history/screens";
import "~/features/citations";
import "~/features/templates";
import "~/features/sync/screens";
import "~/features/export/screens";
import "~/features/blocks/BlockSheetScreens";
import "~/features/palette";
import "~/dev/typingProbe";

registerShellScreens();
registerOnboardingScreens();
registerWriteScreens();
registerNotesScreens();
registerPreviewScreens();
registerFolderScreens();

const root = (p: string) => resolve(process.cwd(), "..", p);

function tsvCodes(file: string): string[] {
  return readFileSync(root(file), "utf8")
    .split("\n")
    .filter((l) => l.trim() && !l.startsWith("#"))
    .map((l) => l.split("\t")[0]!);
}

function pendingCodes(): string[] {
  return tsvCodes("scripts/screens/pending.txt");
}

/** The design's `11F′` is registered as `11F-browser` in the app. */
const screenCode = (code: string) => (code === "11F′" ? "11F-browser" : code);

describe("deep-link coverage", () => {
  it("every artboard code has a registered screen (or is pending)", () => {
    const pending = new Set(pendingCodes());
    const codes = new Set(screenCodes());
    const missing = tsvCodes("scripts/screens/artboards.tsv")
      .filter((code) => !pending.has(code))
      .filter((code) => !codes.has(screenCode(code)));
    expect(missing, `registerScreen missing for: ${missing.join(", ")}`).toEqual([]);
  });

  it("05K states each have their own deterministic deep link", () => {
    const codes = new Set(screenCodes());
    for (const code of ["05K", "05K-loading", "05K-subtitles", "05K-longtitles", "05K-picker"]) {
      expect(codes.has(code), code).toBe(true);
    }
  });
});

describe("--screen animation freeze", () => {
  it("freezes infinite animations at t=0 and leaves finite ones alone", () => {
    const infinite = {
      playState: "running",
      currentTime: 500,
      effect: { getTiming: () => ({ iterations: Infinity }) },
      pause: vi.fn(),
    };
    const once = {
      playState: "running",
      currentTime: 500,
      effect: { getTiming: () => ({ iterations: 1 }) },
      pause: vi.fn(),
    };
    Object.defineProperty(document, "getAnimations", {
      value: () => [infinite, once],
      configurable: true,
      writable: true,
    });
    const stop = freezeInfiniteAnimations();
    expect(infinite.pause).toHaveBeenCalled();
    expect(infinite.currentTime).toBe(0);
    expect(once.pause).not.toHaveBeenCalled();
    expect(once.currentTime).toBe(500);
    stop();
  });
});

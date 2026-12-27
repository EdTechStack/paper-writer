/**
 * Frozen copy of the keyboard map before Issue 13: every label of SHORTCUTS and
 * KEY_LABELS and every match of the old bindings on Mac, Windows and Linux.
 * `todayKeyboard.json` was written from the old map; without user changes the
 * app must keep answering the same (except the named changes of Issue 13).
 */
import { readFileSync } from "node:fs";
import { join } from "node:path";

type Fixture = Record<
  string,
  {
    shortcuts: Record<string, string>;
    keyLabels: Record<string, string>;
    events: Array<Record<string, unknown> & { expect: string | null; target?: "div" | "input" | "editor" }>;
  }
>;

const fixture = JSON.parse(readFileSync(join(__dirname, "todayKeyboard.json"), "utf8")) as Fixture;

function targetFor(kind: "div" | "input" | "editor" | undefined): EventTarget | null {
  if (!kind) return null;
  if (kind === "input") return document.createElement("input");
  if (kind === "editor") {
    const el = document.createElement("div");
    el.className = "cm-editor";
    return el;
  }
  return document.createElement("div");
}

describe("today's keyboard map (frozen before Issue 13)", () => {
  for (const platform of ["mac", "windows", "linux"] as const) {
    it(`keeps every label and match on ${platform}`, async () => {
      vi.resetModules();
      vi.stubEnv("VITE_TW_PLATFORM", platform);
      try {
        const map = await import("../shortcuts");
        const today = fixture[platform]!;
        for (const [id, label] of Object.entries(today.shortcuts)) {
          expect(map.SHORTCUTS[id], `${platform} SHORTCUTS[${id}]`).toBe(label);
        }
        for (const [name, label] of Object.entries(today.keyLabels)) {
          expect((map.KEY_LABELS as Record<string, string>)[name], `${platform} KEY_LABELS.${name}`).toBe(label);
        }
        for (const raw of today.events) {
          const { expect: want, target, getModifierState, ...rest } = raw;
          const altGraph = !!(getModifierState as { altGraph?: boolean } | undefined)?.altGraph;
          const event = {
            ...rest,
            target: targetFor(target),
            ...(altGraph ? { getModifierState: (m: string) => m === "AltGraph" } : {}),
          } as unknown as KeyboardEvent;
          const got = map.matchShortcut(event) ?? null;
          expect(got, `${platform} ${JSON.stringify(rest)}${target ? ` on ${target}` : ""}`).toBe(want);
        }
      } finally {
        vi.unstubAllEnvs();
      }
    });
  }
});

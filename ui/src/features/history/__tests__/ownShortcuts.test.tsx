import { readFileSync } from "node:fs";
import { join } from "node:path";
import { render, screen, waitFor } from "@solidjs/testing-library";
import { afterEach, describe, expect, it } from "vitest";
import type { HistoryEntry } from "~/ipc/client";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { pauseShortcuts, resetShortcut, resetShortcutsForTests, setShortcut, SHORTCUTS } from "~/shell/shortcuts";
import { setHistoryApi } from "../api";
import { NotesHistory } from "../NotesHistory";
import { pressKey } from "../../write/__tests__/keyEvents";

const FREE = "shift+f8";

const entry = (over: Partial<HistoryEntry>): HistoryEntry => ({
  id: "b",
  area: "notes",
  kind: "autosave",
  title: "Edited 3 notes",
  label: "v23.2",
  time: "2026-11-05T12:48:00Z",
  time_label: "13:48",
  day: "2026-11-05",
  day_label: "Today",
  words_added: 24,
  words_removed: 7,
  files: ["notes/a.md"],
  files_label: null,
  meta: null,
  milestone: null,
  papers: [],
  highlights: null,
  notes: null,
  count: null,
  source: null,
  restore_of: null,
  parent: null,
  merge: false,
  author: "Lena",
  ...over,
});
const base = entry({ id: "b", label: "v23.1" });
const target = entry({ id: "t", label: "v23.2" });
const common = () => ({
  projectId: "p",
  entries: [target, base],
  base,
  target,
  now: new Date("2026-11-05T14:36:00Z"),
  onPickBase: () => {},
  onRestore: () => {},
});

const note = (path: string, title: string) => ({
  path,
  title,
  status: "modified" as const,
  words_added: 1,
  words_removed: 0,
  base_body: "A",
  target_body: "B",
  spans: [{ kind: "insert" as const, text: "B" }],
  paper: null,
  paper_title: null,
  paper_authors: null,
  paper_year: null,
  paper_page: null,
  edited_label: "edited today",
  kind: "General",
  pinned: false,
  links: 0,
  meta_changed: false,
});

beforeEach(() => {
  mockCommands({ shortcuts_set: () => ({}), menu_set_shortcuts: () => null });
  setHistoryApi({
    notesCompare: async () => ({
      ok: true,
      data: {
        notes: [note("notes/one.md", "One"), note("notes/two.md", "Two")],
        words_added: 2,
        words_removed: 0,
        summary: "2 notes changed",
        links_added: 0,
      },
    }),
  });
});

afterEach(() => {
  clearMocks();
  resetShortcutsForTests({});
  setHistoryApi(null);
});

describe("history change shortcuts", () => {
  it("next/previous change follow the map, old keys do nothing, reset restores, hints follow", async () => {
    render(() => <NotesHistory {...common()} />);
    await waitFor(() => expect(screen.getByText("Change 1 of 2")).toBeTruthy());
    const changeText = () => screen.getByText(/Change \d of 2/).textContent;
    // Defaults J / K.
    pressKey(document.body, "j");
    expect(changeText()).toBe("Change 2 of 2");
    pressKey(document.body, "k");
    expect(changeText()).toBe("Change 1 of 2");
    const nextBtn = () => screen.getByRole("button", { name: /Next change/ });
    const prevBtn = () => screen.getByRole("button", { name: /Previous change/ });
    expect(nextBtn().title).toBe(`Next change (${SHORTCUTS["history.next-change"]})`);
    expect(nextBtn().getAttribute("aria-label")).toBe(`Next change (${SHORTCUTS["history.next-change"]})`);
    expect(prevBtn().title).toBe(`Previous change (${SHORTCUTS["history.previous-change"]})`);

    await setShortcut("history.next-change", FREE);
    expect(nextBtn().title).toBe(`Next change (${SHORTCUTS["history.next-change"]})`);
    pressKey(document.body, "j");
    expect(changeText()).toBe("Change 1 of 2");
    pressKey(document.body, FREE);
    expect(changeText()).toBe("Change 2 of 2");
    await resetShortcut("history.next-change");
    pressKey(document.body, "j");
    expect(changeText()).toBe("Change 2 of 2");
    pressKey(document.body, "k");
    expect(changeText()).toBe("Change 1 of 2");

    // Previous change moved too.
    await setShortcut("history.previous-change", FREE);
    await setShortcut("history.next-change", []);
    expect(nextBtn().title).toBe("Next change");
    expect(nextBtn().getAttribute("aria-label")).toBe("Next change");
    pressKey(document.body, "j");
    expect(changeText()).toBe("Change 1 of 2");
    pressKey(document.body, FREE);
    expect(changeText()).toBe("Change 1 of 2");
    // Go to 2 with the pill, then previous with the new key; old K is dead.
    screen.getByRole("button", { name: "Next change" }).click();
    expect(changeText()).toBe("Change 2 of 2");
    pressKey(document.body, "k");
    expect(changeText()).toBe("Change 2 of 2");
    pressKey(document.body, FREE);
    expect(changeText()).toBe("Change 1 of 2");
    await resetShortcut("history.previous-change");
    await resetShortcut("history.next-change");
    // Removed previous change has no key.
    await setShortcut("history.previous-change", []);
    expect(prevBtn().title).toBe("Previous change");
    pressKey(document.body, "j");
    expect(changeText()).toBe("Change 2 of 2");
    pressKey(document.body, "k");
    expect(changeText()).toBe("Change 2 of 2");
    await resetShortcut("history.previous-change");

    // Paused shortcuts and text fields/menus run nothing.
    await setShortcut("history.next-change", "shift+f8");
    await resetShortcut("history.next-change");
    const resume = pauseShortcuts();
    pressKey(document.body, "j");
    expect(changeText()).toBe("Change 2 of 2");
    resume();
    pressKey(document.body, "j");
    expect(changeText()).toBe("Change 2 of 2");
    pressKey(document.body, "k");
    expect(changeText()).toBe("Change 1 of 2");
    const input = document.createElement("input");
    document.body.append(input);
    pressKey(input, "j");
    expect(changeText()).toBe("Change 1 of 2");
    input.remove();
    const menu = document.createElement("div");
    menu.setAttribute("role", "menu");
    const item = document.createElement("button");
    menu.append(item);
    document.body.append(menu);
    pressKey(item, "j");
    expect(changeText()).toBe("Change 1 of 2");
    menu.remove();
  });

  it("all three compares use the one shared helper (no per-view J/K copies)", () => {
    const dir = join(process.cwd(), "src/features/history");
    for (const file of ["WritingCompare.tsx", "NotesHistory.tsx", "PapersHistory.tsx"]) {
      const src = readFileSync(join(dir, file), "utf8");
      expect(src, file).toContain('from "./changeKeys"');
      expect(src, file).toContain("useChangeKeys(go)");
      expect(src, file).not.toMatch(/e\.key\s*===?\s*["'][jJkK]["']/);
    }
  });
});

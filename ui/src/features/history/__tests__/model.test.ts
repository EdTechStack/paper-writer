import { describe, expect, it } from "vitest";
import type { HistoryEntry } from "~/ipc/client";
import {
  autosaveRunText,
  backupAction,
  backupText,
  baseOptions,
  buildRows,
  defaultBase,
  historySubtitle,
  notesSummary,
  nowEntry,
  orderPair,
  paperListSummary,
  stepChange,
  unmarkedParts,
  wordsText,
} from "../model";

const entry = (over: Partial<HistoryEntry>): HistoryEntry => ({
  id: "a",
  area: "writing",
  kind: "milestone",
  title: "Edited Chapter 3",
  label: "v24",
  time: "2026-11-05T13:32:00Z",
  time_label: "14:32",
  day: "2026-11-05",
  day_label: "Today",
  words_added: 0,
  words_removed: 0,
  files: [],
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

describe("buildRows", () => {
  it("groups by the day label from Rust and marks the first eyebrow", () => {
    const entries = [
      entry({ id: "c", label: "v24", day: "2026-11-05", day_label: "Today" }),
      entry({ id: "b", label: "v23", day: "2026-11-04", day_label: "Yesterday" }),
      entry({ id: "a", label: "v22", day: "2026-10-28", day_label: "28 October" }),
    ];
    const rows = buildRows(entries, new Set());
    expect(rows.map((r) => r.type)).toEqual(["day", "entry", "day", "entry", "day", "entry"]);
    expect(rows[0]).toMatchObject({ label: "Today", first: true });
    expect(rows[2]).toMatchObject({ label: "Yesterday", first: false });
  });

  it("collapses runs of more than three autosaves and expands them in place", () => {
    const autos = [1, 2, 3, 4].map((n) =>
      entry({
        id: `auto${n}`,
        kind: "autosave",
        label: `v22.${n}`,
        title: "Autosave",
        time_label: `1${n}:00`,
        words_added: 10 * n,
        words_removed: 0,
      }),
    );
    const rows = buildRows(autos, new Set());
    expect(rows[1]).toMatchObject({ type: "autosaves", expanded: false });
    const open = buildRows(autos, new Set(["auto:auto1"]));
    expect(open).toHaveLength(6);
    expect(open[1]).toMatchObject({ type: "autosaves", expanded: true });
    expect(open.filter((r) => r.type === "entry")).toHaveLength(4);
  });

  it("leaves three autosaves as individual rows", () => {
    const autos = [1, 2, 3].map((n) => entry({ id: `auto${n}`, kind: "autosave", label: null }));
    expect(buildRows(autos, new Set()).filter((r) => r.type === "autosaves")).toHaveLength(0);
  });

  it("collapses a run that crosses midnight under its newest day (05A)", () => {
    const autos = [1, 2, 3, 4, 5].map((n) =>
      entry({
        id: `auto${n}`,
        kind: "autosave",
        label: `v22.${6 - n}`,
        day: n <= 3 ? "2026-11-05" : "2026-11-04",
        day_label: n <= 3 ? "Today" : "Yesterday",
      }),
    );
    const rows = buildRows(autos, new Set());
    expect(rows[0]).toMatchObject({ type: "day", label: "Today" });
    expect(rows[1]).toMatchObject({ type: "autosaves" });
    expect(rows.filter((r) => r.type === "day")).toHaveLength(1);
  });
});

describe("compare pairs", () => {
  const entries = [
    entry({ id: "v24", label: "v24" }),
    entry({ id: "auto", kind: "autosave", label: "v23.1" }),
    entry({ id: "v23", label: "v23" }),
    entry({ id: "v22", label: "v22" }),
  ];

  it("compares a milestone with the previous milestone, across autosaves", () => {
    expect(defaultBase(entries, "v24")?.id).toBe("v23");
    expect(defaultBase(entries, "v23")?.id).toBe("v22");
    expect(defaultBase(entries, "v22")).toBeNull();
  });

  it("compares an autosave with the commit right before it", () => {
    expect(defaultBase(entries, "auto")?.id).toBe("v23");
  });

  it("orders a ⌘-clicked pair older → newer", () => {
    expect(orderPair(entries, "v24", "v22")).toEqual({ base: "v22", target: "v24" });
    expect(orderPair(entries, "v22", "v24")).toEqual({ base: "v22", target: "v24" });
  });

  it("falls back to the stored first parent for library rows", () => {
    const lib = entry({ id: "lib", kind: "milestone", label: null, parent: "v23" });
    expect(defaultBase([entry({ id: "v24" }), lib, ...entries.slice(2)], "lib")?.id).toBe("v23");
  });

  it("builds the 05K picker: previous point, last milestone, older milestones, Now", () => {
    const now = new Date("2026-11-05T14:36:00Z");
    const target = entries[0]!;
    const options = baseOptions(entries, target, entries[2]!, now);
    expect(options.map((o) => o.label)).toEqual(["Previous point", "Last milestone", "Edited Chapter 3", "Now"]);
    expect(options[0]!.meta).toBe("v23.1");
    expect(options[1]!.meta).toBe("v23");
    expect(options[1]!.checked).toBe(true);
    const nowOption = options.find((o) => o.entry.id === "now")!;
    expect(nowOption.separator).toBe(true);
    const all = baseOptions(
      [entry({ id: "v24", label: "v24" }), entry({ id: "v23", label: "v23" }), entry({ id: "v22", label: "v22", title: "Sent to supervisor" })],
      entry({ id: "v24", label: "v24" }),
      null,
      now,
    );
    expect(all.some((o) => o.label === "Sent to supervisor")).toBe(true);
  });
});

describe("copy", () => {
  it("writes word deltas with a true minus", () => {
    expect(wordsText(412, 36)).toBe("+412 −36 words");
    expect(wordsText(0, 0)).toBe("no word changes");
    expect(autosaveRunText([{ label: "v22.5", words_added: 10, words_removed: 0 }, { label: "v22.1", words_added: 10, words_removed: 0 }])).toBe(
      "2 autosaves · v22.1–v22.5",
    );
    expect(autosaveRunText([{ label: null, words_added: 240, words_removed: 0 }])).toBe("1 autosave · +240 words");
  });

  it("writes the Notes and Papers content headlines", () => {
    expect(notesSummary(3)).toBe("3 notes changed");
    expect(notesSummary(0)).toBe("No note changes");
    expect(paperListSummary(2, 1, "v22")).toBe("Paper list · 2 added, 1 removed since v22");
  });

  it("shows Now in the compare chip", () => {
    expect(nowEntry(new Date("2026-11-05T14:36:00Z")).id).toBe("now");
  });

  it("builds the toolbar subtitle for every backup state", () => {
    const now = new Date("2026-11-05T13:36:00Z");
    const idle = { state: "idle" as const, lastPushAt: Date.parse("2026-11-05T13:32:00Z"), reason: null };
    expect(historySubtitle("24 milestones", idle, now)).toBe("24 milestones · backed up to GitHub 4 min ago");
    expect(backupText({ state: "pushing", lastPushAt: null, reason: null }, now)).toBe("backing up…");
    expect(backupText({ state: "failed", lastPushAt: null, reason: "offline" }, now)).toBe("backup failed");
    expect(backupAction({ state: "failed", lastPushAt: null, reason: "offline" })).toBe("retry");
    expect(historySubtitle("24 milestones", { state: "not-connected", lastPushAt: null, reason: null }, now)).toBe(
      "24 milestones · not backed up yet",
    );
    expect(backupAction({ state: "not-connected", lastPushAt: null, reason: null })).toBe("setup");
    expect(historySubtitle("24 milestones", { state: "local-only", lastPushAt: null, reason: null }, now)).toBe(
      "24 milestones · only on this Mac",
    );
    expect(historySubtitle(null, null, now)).toBe("");
  });

  it("clamps J/K stepping", () => {
    expect(stepChange(0, 4, 1)).toBe(1);
    expect(stepChange(4, 4, 1)).toBe(4);
    expect(stepChange(1, 4, -1)).toBe(1);
    expect(stepChange(0, 0, 1)).toBe(0);
  });

  it("joins the parts latexdiff could not mark", () => {
    expect(unmarkedParts([])).toBe("");
    expect(unmarkedParts(["Appendix A"])).toBe("Appendix A");
    expect(unmarkedParts(["Appendix A", "Section 5"])).toBe("Appendix A and Section 5");
    expect(unmarkedParts(["A", "B", "C"])).toBe("A, B and C");
  });
});

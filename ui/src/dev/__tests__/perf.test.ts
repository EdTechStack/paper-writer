import { describe, expect, it } from "vitest";
import { ipcBreakdown, summarize, type IpcRecord } from "~/dev/ipcStats";
import { DROPPED_MS, JUMP_MS, frameSummary } from "~/dev/frameStats";
import { isPerfHudShortcut } from "~/dev/PerfHud";

const rec = (name: string, ms: number): IpcRecord => ({ name, ms, start: 0, end: ms, ok: true });

describe("perf parsers", () => {
  it("summarize returns p50/p95/max and handles an empty list", () => {
    expect(summarize([])).toEqual({ count: 0, p50_ms: 0, p95_ms: 0, max_ms: 0 });
    const s = summarize([1, 2, 3, 40]);
    expect(s.count).toBe(4);
    expect(s.p50_ms).toBe(3);
    expect(s.max_ms).toBe(40);
    expect(summarize([10, 20]).p50_ms).toBe(20);
  });

  it("ipcBreakdown groups by command and sorts by total time", () => {
    const rows = [rec("library_list", 12), rec("doc_edit", 3), rec("doc_edit", 5), rec("library_list", 1)];
    const out = ipcBreakdown(rows);
    expect(out.map((r) => r.name)).toEqual(["library_list", "doc_edit"]);
    expect(out[0]!.count).toBe(2);
    expect(out[0]!.total_ms).toBe(13);
  });

  it("frameSummary counts dropped frames and jumps with the documented thresholds", () => {
    const frames = [8, 8, DROPPED_MS, 8, JUMP_MS, 8];
    const s = frameSummary(frames);
    expect(s.frames).toBe(6);
    expect(s.dropped).toBe(2);
    expect(s.jumps).toBe(1);
    expect(s.max_frame_ms).toBe(JUMP_MS);
  });

  it("frameSummary of a smooth 120 Hz run has no drops", () => {
    const s = frameSummary(Array.from({ length: 240 }, () => 8.3));
    expect(s.dropped).toBe(0);
    expect(s.jumps).toBe(0);
  });
});

describe("Perf HUD shortcut", () => {
  const key = (over: Partial<KeyboardEvent>) =>
    ({
      altKey: false,
      ctrlKey: false,
      metaKey: false,
      shiftKey: false,
      code: "",
      key: "",
      repeat: false,
      ...over,
    }) as KeyboardEvent;

  it("toggles on ⌃⌥⌘P only", () => {
    expect(isPerfHudShortcut(key({ ctrlKey: true, altKey: true, metaKey: true, code: "KeyP", key: "p" }))).toBe(true);
    // Option may change the produced character; the physical code still matches.
    expect(isPerfHudShortcut(key({ ctrlKey: true, altKey: true, metaKey: true, code: "KeyP", key: "π" }))).toBe(true);
    expect(isPerfHudShortcut(key({ ctrlKey: true, altKey: true, metaKey: true, code: "KeyP", key: "P" }))).toBe(true);
  });

  it("leaves ⌥⌘P to Open Preview in New Window", () => {
    expect(isPerfHudShortcut(key({ altKey: true, metaKey: true, code: "KeyP", key: "p" }))).toBe(false);
    expect(isPerfHudShortcut(key({ ctrlKey: true, metaKey: true, code: "KeyP", key: "p" }))).toBe(false);
    expect(
      isPerfHudShortcut(key({ ctrlKey: true, altKey: true, shiftKey: true, metaKey: true, code: "KeyP", key: "p" })),
    ).toBe(false);
    expect(
      isPerfHudShortcut(key({ ctrlKey: true, altKey: true, metaKey: true, code: "KeyP", key: "p", repeat: true })),
    ).toBe(false);
    expect(isPerfHudShortcut(key({ ctrlKey: true, altKey: true, metaKey: true, code: "KeyK", key: "k" }))).toBe(false);
  });
});

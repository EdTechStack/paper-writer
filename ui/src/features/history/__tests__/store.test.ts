import { beforeEach, describe, expect, it, vi } from "vitest";
import type { HistoryEntry } from "~/ipc/client";
import { setHistoryApi } from "../api";
import { comparison, handleHistoryChanged, listOf, loadHistory, resetHistoryStore, selectEntry, setArea } from "../store";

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

const V24 = entry({ id: "v24", label: "v24" });
const AUTO = entry({ id: "auto", kind: "autosave", label: null });
const V23 = entry({ id: "v23", label: "v23", day_label: "Yesterday" });

beforeEach(() => {
  resetHistoryStore();
  setHistoryApi(null);
});

describe("history store", () => {
  it("loads a page, caches it per filter, and selects the newest version", async () => {
    const list = vi.fn(async () => ({ ok: true as const, data: { entries: [AUTO, V24, V23], next: null, versionsLabel: "24 milestones", latest: 24 } }));
    setHistoryApi({ list });
    await loadHistory("p");
    expect(list).toHaveBeenCalledWith("p", "writing", null);
    expect(listOf("p")?.entries).toHaveLength(3);
    expect(listOf("p")?.versions).toBe("24 milestones");
    expect(comparison("p")?.target.id).toBe("v24");

    // A revisit uses the cached page (no second request).
    await loadHistory("p");
    expect(list).toHaveBeenCalledTimes(1);
  });

  it("⌘-click compares two rows, older → newer", async () => {
    setHistoryApi({
      list: async () => ({ ok: true, data: { entries: [V24, V23], next: null, versionsLabel: null, latest: 24 } }),
    });
    await loadHistory("p");
    selectEntry("p", "v23");
    selectEntry("p", "v24", { meta: true });
    expect(comparison("p")?.base?.id).toBe("v23");
    expect(comparison("p")?.target.id).toBe("v24");
  });

  it("keeps a list per filter and reloads that filter once", async () => {
    const list = vi.fn(async (_p: string, area: string) => ({
      ok: true as const,
      data: {
        entries: area === "papers" ? [entry({ id: "lib", kind: "milestone", label: null })] : [V24],
        next: null,
        versionsLabel: "24 milestones",
        latest: 24,
      },
    }));
    setHistoryApi({ list });
    await loadHistory("p");
    setArea("p", "papers");
    await vi.waitFor(() => expect(listOf("p", "papers")?.entries[0]?.id).toBe("lib"));
    expect(listOf("p", "writing")?.entries[0]?.id).toBe("v24");
  });

  it("surfaces a load error without dropping the cached rows", async () => {
    setHistoryApi({ list: async () => ({ ok: false, error: { kind: "Internal", message: "git failed", detail: null } }) });
    await loadHistory("p");
    expect(listOf("p")?.loaded).toBe(true);
    expect(listOf("p")?.error).toBe("git failed");
  });
});

describe("history change events", () => {
  it("does not fetch the timeline for autosaves while History was never opened", async () => {
    vi.useFakeTimers();
    const list = vi.fn(async () => ({ ok: true as const, data: { entries: [V24], next: null, versionsLabel: null, latest: 24 } }));
    setHistoryApi({ list, changedSinceVersion: async () => ({ ok: true as const, data: [] }) });
    handleHistoryChanged("p", 25, 10);
    await vi.advanceTimersByTimeAsync(20);
    expect(list).not.toHaveBeenCalled();
    vi.useRealTimers();
  });

  it("coalesces a burst of commits into one reload of an open timeline", async () => {
    const list = vi.fn(async () => ({ ok: true as const, data: { entries: [V24], next: null, versionsLabel: null, latest: 24 } }));
    setHistoryApi({ list, changedSinceVersion: async () => ({ ok: true as const, data: [] }) });
    await loadHistory("p");
    list.mockClear();
    vi.useFakeTimers();
    handleHistoryChanged("p", 25, 10);
    handleHistoryChanged("p", 26, 10);
    handleHistoryChanged("p", 26, 10);
    await vi.advanceTimersByTimeAsync(20);
    expect(list).toHaveBeenCalledTimes(1);
    vi.useRealTimers();
  });
});

import { fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { createSignal } from "solid-js";
import { describe, expect, it, vi } from "vitest";
import { setReducedMotionOverride, tapMotion } from "~/design/motion";
import type { HistoryEntry } from "~/ipc/client";
import { Timeline } from "../Timeline";

const entry = (over: Partial<HistoryEntry>): HistoryEntry => ({
  id: "a",
  area: "writing",
  kind: "milestone",
  title: "Drafted Table 3.1 and §3.1",
  label: "v24",
  time: "2026-11-05T13:32:00Z",
  time_label: "14:32",
  day: "2026-11-05",
  day_label: "Today",
  words_added: 412,
  words_removed: 36,
  files: ["chapters/03-retrieval.typ"],
  files_label: "03-retrieval.typ",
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

const props = (over: Partial<Parameters<typeof Timeline>[0]> = {}) => ({
  entries: [],
  selected: null,
  expanded: [],
  hasMore: false,
  loading: false,
  onSelect: vi.fn(),
  onToggleRun: vi.fn(),
  onMove: vi.fn(),
  onLoadMore: vi.fn(),
  ...over,
});

describe("05A Timeline", () => {
  it("renders a milestone row with version, word deltas and its flag", () => {
    render(() => <Timeline {...props({ entries: [entry({})], selected: "a" })} />);
    expect(screen.getByText("Drafted Table 3.1 and §3.1")).toBeInTheDocument();
    expect(screen.getByText("v24")).toBeInTheDocument();
    expect(screen.getByText("+412")).toBeInTheDocument();
    expect(screen.getByText("−36 words")).toBeInTheDocument();
    expect(screen.getByText("Drafted Table 3.1 and §3.1").closest("[role=listitem]")).toHaveAttribute("aria-current", "true");
  });

  it("shows the PDF pill on a milestone with an export", () => {
    const milestone = entry({
      id: "m",
      title: "Sent to supervisor",
      label: "v22",
      milestone: {
        tag: "milestone/v22",
        title: "Sent to supervisor",
        note: null,
        export_path: "exports/Thesis_v22_review.pdf",
        export_file: null,
        pages: 38,
        pill: "PDF · 38 pp",
      },
    });
    render(() => <Timeline {...props({ entries: [milestone] })} />);
    expect(screen.queryByText("Milestone")).not.toBeInTheDocument();
    const pill = screen.getByText("PDF · 38 pp");
    expect(pill).toBeInTheDocument();
    // The PDF is gone: the pill offers "Re-export from v22".
    expect(pill.closest("button")).toHaveAttribute("title", "Re-export from v22");
  });

  it("labels an autosave with its sub-version and word delta", () => {
    const auto = entry({
      id: "a23.1",
      kind: "autosave",
      title: "Edited §3.1",
      label: "v23.1",
      time_label: "13:10",
      words_added: 88,
      words_removed: 0,
      meta: "+88 words",
    });
    render(() => <Timeline {...props({ entries: [auto] })} />);
    expect(screen.getByText("Edited §3.1")).toBeInTheDocument();
    expect(screen.getByText("v23.1 · +88 words")).toBeInTheDocument();
  });

  it("shows note autosaves as titled rows", () => {
    const note = entry({
      id: "n",
      kind: "autosave",
      title: "New note: Tessera critique",
      label: "v23.2",
      time_label: "13:48",
      words_added: 186,
      words_removed: 0,
      meta: "+186 words",
    });
    render(() => <Timeline {...props({ entries: [note] })} />);
    expect(screen.getByText("New note: Tessera critique")).toBeInTheDocument();
    expect(screen.getByText("v23.2 · +186 words")).toBeInTheDocument();
  });

  it("folds more than three autosaves into one expandable row", () => {
    const autos = [1, 2, 3, 4].map((n) =>
      entry({
        id: `auto${n}`,
        kind: "autosave",
        title: "Autosave",
        label: `v22.${5 - n}`,
        time_label: `1${n}:00`,
        words_added: 60,
        words_removed: 0,
        meta: "+60 words",
      }),
    );
    const onToggleRun = vi.fn();
    render(() => <Timeline {...props({ entries: autos, onToggleRun })} />);
    expect(screen.getByText("4 autosaves · v22.1–v22.4")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: /4 autosaves/ }));
    expect(onToggleRun).toHaveBeenCalledWith("auto:auto1");
  });

  it("⌘-click asks for a two-row comparison; a plain click replaces the selection", () => {
    const onSelect = vi.fn();
    render(() => <Timeline {...props({ entries: [entry({ id: "a" })], onSelect })} />);
    const row = screen.getByText("Drafted Table 3.1 and §3.1");
    fireEvent.click(row);
    fireEvent.click(row, { metaKey: true });
    expect(onSelect).toHaveBeenNthCalledWith(1, "a", false);
    expect(onSelect).toHaveBeenNthCalledWith(2, "a", true);
  });

  it("slides one selection marker between rows (C7)", async () => {
    const heights: Record<string, number> = { a: 30, b: 42 };
    const tops: Record<string, number> = { a: 0, b: 70 };
    vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockImplementation(function (this: HTMLElement) {
      return heights[this.dataset.entry ?? ""] ?? 0;
    });
    vi.spyOn(HTMLElement.prototype, "offsetTop", "get").mockImplementation(function (this: HTMLElement) {
      return tops[this.dataset.entry ?? ""] ?? 0;
    });
    const seen: Array<Record<string, unknown>> = [];
    tapMotion((_el, to) => seen.push(to as Record<string, unknown>));
    const [selected, setSelected] = createSignal<string | null>("a");
    const entries = [entry({ id: "a", title: "One" }), entry({ id: "b", title: "Two", label: "v23" })];
    render(() => <Timeline {...props({ entries, selected: selected() })} />);

    setSelected("b");
    await waitFor(() => expect(seen.some((to) => to.y === 70)).toBe(true));
    // The marker grows to the new row's height, all on the default spring.
    expect(seen.find((to) => to.y === 70)).toMatchObject({ scaleY: 42 / 30 });
    vi.restoreAllMocks();
    setReducedMotionOverride(null);
    tapMotion(null);
  });
});

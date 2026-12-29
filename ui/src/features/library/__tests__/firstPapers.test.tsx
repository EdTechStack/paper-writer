/**
 * A paper that comes in while the list is open (browser import, owner 2026-12-29): every row keeps
 * being measured, or the rows end up on top of each other until the view is opened again.
 */
import { render, screen, waitFor } from "@solidjs/testing-library";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { createSignal } from "solid-js";
import type { PaperRow } from "~/ipc/client";
import type { Library } from "../controller";
import { PaperList } from "../PaperList";

const observed = new Set<Element>();
class FakeResizeObserver {
  private own = new Set<Element>();
  observe(el: Element) {
    this.own.add(el);
    observed.add(el);
  }
  unobserve(el: Element) {
    this.own.delete(el);
    observed.delete(el);
  }
  disconnect() {
    for (const el of this.own) observed.delete(el);
    this.own.clear();
  }
}

beforeEach(() => {
  observed.clear();
  vi.stubGlobal("ResizeObserver", FakeResizeObserver);
  // jsdom has no layout: the list is 760 high, a row 52.
  vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(52);
  vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(760);
  vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(880);
});
afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

function paper(key: string): PaperRow {
  return {
    project_id: "p1", citekey: key, title: `Title ${key}`, authors_short: "Hoffmann", year: 2020, venue: null,
    reading: "unread", percent: 0, cited_in: [], highlight_count: 0, note_count: 0, added: "2026-12-29T08:00:00Z",
    thumb_url: null, has_pdf: true, attachment_status: "present", pdf_sha: null, is_new: false, needs_review: false,
    project_title: null, search_match: null,
  };
}

it("measures every row after the first papers came in", async () => {
  const [rows, setRows] = createSignal<PaperRow[]>([]);
  const selection = { keys: new Set<string>(), anchor: null, focus: null };
  const lib = {
    rows, pending: () => [], across: () => false, order: () => rows().map((r) => r.citekey), selection: () => selection,
    setSelection: () => {}, selectMode: () => false, sort: () => null, setSort: () => {}, revealed: () => null,
    projectId: () => "p1", reveal: () => {},
  } as unknown as Library;
  render(() => <PaperList lib={lib} footer onRowClick={() => {}} onOpen={() => {}} />);
  const slots = () => [...document.querySelectorAll<HTMLElement>("[data-index]")];
  const settled = async (count: number) => {
    await waitFor(() => expect(slots()).toHaveLength(count));
    await new Promise((r) => setTimeout(r));
    for (const slot of slots()) expect(observed.has(slot), slot.textContent ?? "").toBe(true);
  };
  await settled(1);

  setRows([paper("first")]);
  await settled(2);
  const first = screen.getByText("Title first").closest("[data-index]");

  setRows([paper("second"), paper("first")]);
  await settled(3);
  expect(screen.getByText("Title first").closest("[data-index]")).toBe(first);
  expect(first?.getAttribute("data-index")).toBe("1");
});

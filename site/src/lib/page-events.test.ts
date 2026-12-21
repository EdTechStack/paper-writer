import { describe, expect, it, vi } from "vitest";
import {
  consumePendingHighlight,
  consumePendingTileSheet,
  HIGHLIGHT_EVENT,
  onHighlightRequest,
  onTileSheetRequest,
  requestHighlight,
  requestTileSheet,
  TILE_SHEET_EVENT,
} from "./page-events";

describe("tile sheet events", () => {
  it("dispatches the sheet id and stops after unsubscribe", () => {
    const target = new EventTarget();
    const seen: string[] = [];
    const off = onTileSheetRequest((id) => seen.push(id), target);
    requestTileSheet("research", target);
    requestTileSheet("writing", target);
    off();
    requestTileSheet("notes", target);
    expect(seen).toEqual(["research", "writing"]);
  });

  it("uses the named tile sheet event", () => {
    const target = new EventTarget();
    const listener = vi.fn();
    target.addEventListener(TILE_SHEET_EVENT, listener);
    requestTileSheet("history", target);
    expect(listener).toHaveBeenCalledTimes(1);
    expect((listener.mock.calls[0]![0] as CustomEvent).detail).toEqual({ id: "history" });
  });

  it("has no pending request outside the browser", () => {
    expect(consumePendingTileSheet()).toBeNull();
  });
});

describe("highlight events", () => {
  it("dispatches 1-based card numbers and ignores invalid ones", () => {
    const target = new EventTarget();
    const seen: number[] = [];
    const off = onHighlightRequest((card) => seen.push(card), target);
    requestHighlight(5, target);
    requestHighlight(0, target);
    requestHighlight(2.5, target);
    off();
    requestHighlight(3, target);
    expect(seen).toEqual([5]);
  });

  it("uses the named highlight event", () => {
    const target = new EventTarget();
    const listener = vi.fn();
    target.addEventListener(HIGHLIGHT_EVENT, listener);
    requestHighlight(7, target);
    expect(listener).toHaveBeenCalledTimes(1);
    expect((listener.mock.calls[0]![0] as CustomEvent).detail).toEqual({ card: 7 });
  });

  it("has no pending request outside the browser", () => {
    expect(consumePendingHighlight()).toBeNull();
  });
});

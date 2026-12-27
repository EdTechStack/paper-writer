import { describe, expect, it, vi } from "vitest";
import { registerBackground } from "./background";
import { FakeChrome } from "./test-helpers";

describe("background icon click", () => {
  it("opens the side panel for that window and records a fresh click for the tab", async () => {
    const chrome = new FakeChrome();
    registerBackground(chrome.api);
    expect(chrome.actionListeners).toHaveLength(1);
    const before = Date.now();
    chrome.actionListeners[0]?.({ id: 7, windowId: 3, url: "https://example.org" });
    await Promise.resolve();
    expect(chrome.openedPanels).toEqual([3]);
    const click = chrome.session.map.get("click") as { at: number; tabId: number };
    expect(click.tabId).toBe(7);
    expect(click.at).toBeGreaterThanOrEqual(before);
    expect(click.at).toBeLessThanOrEqual(Date.now());
  });

  it("still records the click if the panel cannot open", async () => {
    const chrome = new FakeChrome();
    const error = vi.spyOn(console, "error").mockImplementation(() => {});
    const original = chrome.api.sidePanel.open;
    chrome.api.sidePanel.open = async () => {
      throw new Error("no panel");
    };
    registerBackground(chrome.api);
    chrome.actionListeners[0]?.({ id: 8, windowId: 4 });
    await Promise.resolve();
    await Promise.resolve();
    expect(error).toHaveBeenCalled();
    expect(chrome.session.map.get("click")).toMatchObject({ tabId: 8 });
    chrome.api.sidePanel.open = original;
    error.mockRestore();
  });
});

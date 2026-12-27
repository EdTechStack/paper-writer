import { describe, expect, it, vi } from "vitest";
import { registerBackground, reloadAfterPanel } from "./background";
import { PENDING_RELOAD_KEY, RELOAD_KEY } from "./reload";
import { FakeChrome, FakeConnectedPort } from "./test-helpers";

async function settle(rounds = 6): Promise<void> {
  for (let i = 0; i < rounds; i++) await Promise.resolve();
}

describe("background icon click", () => {
  it("opens the side panel for that window and records windowId, tabId and time", async () => {
    const chrome = new FakeChrome();
    registerBackground(chrome.api);
    expect(chrome.actionListeners).toHaveLength(1);
    const before = Date.now();
    chrome.actionListeners[0]?.({ id: 7, windowId: 3, url: "https://example.org" });
    await Promise.resolve();
    expect(chrome.openedPanels).toEqual([3]);
    const click = chrome.session.map.get("click") as { at: number; tabId: number; windowId: number };
    expect(click.tabId).toBe(7);
    expect(click.windowId).toBe(3);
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
    chrome.actionListeners[0]?.({ id: 8, windowId: 4, url: "https://example.org" });
    await Promise.resolve();
    await Promise.resolve();
    expect(error).toHaveBeenCalled();
    expect(chrome.session.map.get("click")).toMatchObject({ tabId: 8, windowId: 4 });
    chrome.api.sidePanel.open = original;
    error.mockRestore();
  });
});

describe("background panel port", () => {
  it("reloads once for a pending extension version when the panel port closes", async () => {
    const chrome = new FakeChrome();
    registerBackground(chrome.api);
    chrome.local.map.set(PENDING_RELOAD_KEY, "0.11.0");
    const port = chrome.api.runtime.connect?.({ name: "panel" });
    expect(port).toBeInstanceOf(FakeConnectedPort);
    port?.disconnect();
    await settle();
    expect(chrome.reloads).toHaveLength(1);
    expect(chrome.local.map.get(RELOAD_KEY)).toBe("0.11.0");
    expect(chrome.local.map.get(PENDING_RELOAD_KEY)).toBeNull();

    // A second close for the same version does not reload again.
    chrome.local.map.set(PENDING_RELOAD_KEY, "0.11.0");
    const port2 = chrome.api.runtime.connect?.({ name: "panel" });
    port2?.disconnect();
    await settle();
    expect(chrome.reloads).toHaveLength(1);
    expect(chrome.local.map.get(PENDING_RELOAD_KEY)).toBeNull();

    // A newer version reloads once more.
    chrome.local.map.set(PENDING_RELOAD_KEY, "0.12.0");
    const port3 = chrome.api.runtime.connect?.({ name: "panel" });
    port3?.disconnect();
    await settle();
    expect(chrome.reloads).toHaveLength(2);
    expect(chrome.local.map.get(RELOAD_KEY)).toBe("0.12.0");
  });

  it("ignores ports that are not the panel", async () => {
    const chrome = new FakeChrome();
    registerBackground(chrome.api);
    chrome.local.map.set(PENDING_RELOAD_KEY, "0.11.0");
    const port = new FakeConnectedPort("other");
    for (const listener of chrome.connectListeners) listener(port);
    port.disconnect();
    await settle();
    expect(chrome.reloads).toHaveLength(0);
    expect(chrome.local.map.get(PENDING_RELOAD_KEY)).toBe("0.11.0");
  });

  it("does nothing when no version is pending", async () => {
    const chrome = new FakeChrome();
    await reloadAfterPanel(chrome.api);
    expect(chrome.reloads).toHaveLength(0);
  });
});

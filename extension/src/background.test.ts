import { describe, expect, it, vi } from "vitest";
import { HELLO_RETRIES, HELLO_RETRY_MS, STARTUP_HELLO_KEY, registerBackground, reloadAfterPanel } from "./background";
import { PENDING_RELOAD_KEY, RELOAD_KEY } from "./reload";
import type { Request } from "./protocol";
import { FakeChrome, FakeConnectedPort } from "./test-helpers";

async function settle(rounds = 6): Promise<void> {
  for (let i = 0; i < rounds; i++) await Promise.resolve();
}

async function waitUntil(check: () => boolean, timeout = 2000): Promise<void> {
  const start = Date.now();
  while (!check()) {
    if (Date.now() - start > timeout) throw new Error("Timed out waiting");
    await new Promise((resolve) => setTimeout(resolve, 5));
  }
}

function respondNativeHello(chrome: FakeChrome, extensionVersion = "0.10.0"): Request[] {
  const requests: Request[] = [];
  chrome.onNativePort = (port) => {
    port.onPost = (message) => {
      const request = message as Request;
      requests.push(request);
      if (request.body.type === "hello") {
        port.emit({
          re: request.seq,
          body: {
            type: "hello",
            protocol: 1,
            app_version: "0.10.0",
            extension_version: extensionVersion,
            app_running: true,
            projects: [{ id: "p1", title: "Adaptive Retrieval" }],
            project: "p1",
          },
        });
      }
    };
  };
  return requests;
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

describe("background startup hello", () => {
  it("sends one hello with version_name on worker start, closes the port, and not again in the same browser start", async () => {
    const chrome = new FakeChrome();
    chrome.manifestVersion = "0.11.0";
    chrome.manifestVersionName = "0.11.0-rc.1";
    const requests = respondNativeHello(chrome, "0.11.0-rc.1");
    registerBackground(chrome.api);
    expect(chrome.installedListeners).toHaveLength(1);
    expect(chrome.startupListeners).toHaveLength(1);
    await waitUntil(() => chrome.nativePorts.length === 1 && (chrome.nativePorts[0]?.closed ?? false));
    await settle(20);
    const hellos = requests.filter((request) => request.body.type === "hello");
    expect(hellos).toHaveLength(1);
    expect((hellos[0]?.body as { extension_version?: string }).extension_version).toBe("0.11.0-rc.1");
    expect(chrome.connectNativeCalls).toBe(1);
    expect(chrome.nativePorts[0]?.closed).toBe(true);
    expect(chrome.session.map.get(STARTUP_HELLO_KEY)).toBe(true);

    for (const listener of chrome.installedListeners) listener();
    for (const listener of chrome.startupListeners) listener();
    await settle(20);
    expect(chrome.connectNativeCalls).toBe(1);

    // Service worker starts again in the same browser: the storage.session mark stops it.
    registerBackground(chrome.api);
    await settle(20);
    expect(chrome.connectNativeCalls).toBe(1);

    // A new browser start has a fresh storage.session and sends one hello again.
    const next = new FakeChrome();
    respondNativeHello(next);
    registerBackground(next.api);
    await waitUntil(() => next.nativePorts.length === 1 && (next.nativePorts[0]?.closed ?? false));
    expect(next.connectNativeCalls).toBe(1);
  });

  it("reloads itself from rc.1 to rc.2 after the startup hello", async () => {
    const chrome = new FakeChrome();
    chrome.manifestVersion = "0.11.0";
    chrome.manifestVersionName = "0.11.0-rc.1";
    respondNativeHello(chrome, "0.11.0-rc.2");
    registerBackground(chrome.api);
    await waitUntil(() => chrome.reloads.length === 1);
    await settle(10);
    expect(chrome.reloads).toHaveLength(1);
    expect(chrome.local.map.get(RELOAD_KEY)).toBe("0.11.0-rc.2");
    expect(chrome.local.map.get(PENDING_RELOAD_KEY)).toBeNull();
  });

  it("is quiet when the helper is not there, and asks again at the next worker start", async () => {
    const chrome = new FakeChrome();
    const error = vi.spyOn(console, "error").mockImplementation(() => {});
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
    registerBackground(chrome.api);
    await waitUntil(() => chrome.session.map.get(STARTUP_HELLO_KEY) === false);
    await settle(20);
    await new Promise((resolve) => setTimeout(resolve, 10));
    expect(chrome.connectNativeCalls).toBe(1);
    expect(chrome.reloads).toHaveLength(0);
    expect(error).not.toHaveBeenCalled();
    expect(warn).not.toHaveBeenCalled();
    error.mockRestore();
    warn.mockRestore();
  });

  it("asks again while the setup is still on its way", async () => {
    vi.useFakeTimers();
    try {
      const chrome = new FakeChrome();
      registerBackground(chrome.api);
      await vi.advanceTimersByTimeAsync(HELLO_RETRY_MS - 1);
      expect(chrome.connectNativeCalls).toBe(1);
      respondNativeHello(chrome);
      await vi.advanceTimersByTimeAsync(HELLO_RETRY_MS);
      expect(chrome.session.map.get(STARTUP_HELLO_KEY)).toBe(true);
      const calls = chrome.connectNativeCalls;
      expect(calls).toBe(2);
      await vi.advanceTimersByTimeAsync(HELLO_RETRY_MS * HELLO_RETRIES);
      expect(chrome.connectNativeCalls).toBe(calls);
    } finally {
      vi.useRealTimers();
    }
  });

  it("stops asking after about a minute", async () => {
    vi.useFakeTimers();
    try {
      const chrome = new FakeChrome();
      registerBackground(chrome.api);
      await vi.advanceTimersByTimeAsync(HELLO_RETRY_MS * (HELLO_RETRIES + 5));
      expect(chrome.connectNativeCalls).toBe(HELLO_RETRIES + 1);
    } finally {
      vi.useRealTimers();
    }
  });
});

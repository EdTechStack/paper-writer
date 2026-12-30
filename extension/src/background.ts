import type { ChromeApi } from "./chrome";
import { HOST_NAME, HelperClient } from "./client";
import { detectBrowser } from "./browser";
import { PENDING_RELOAD_KEY, RELOAD_KEY } from "./reload";
import { manifestVersion } from "./version";

export const STARTUP_HELLO_KEY = "startupHelloSent";

/** After a failed hello the setup may still be on its way: ask again for about a minute. */
export const HELLO_RETRIES = 12;
export const HELLO_RETRY_MS = 5_000;

/** One quiet hello at browser start / extension install so the app's setup sheet sees it. */
/** Resolves to false when the helper did not answer. */
export async function startupHello(api: ChromeApi): Promise<boolean> {
  try {
    const stored = await api.storage.session.get(STARTUP_HELLO_KEY);
    if (stored[STARTUP_HELLO_KEY] === true) return true;
    await api.storage.session.set({ [STARTUP_HELLO_KEY]: true });
    const manifest =
      typeof api.runtime.getManifest === "function" ? api.runtime.getManifest() : undefined;
    const client = new HelperClient({
      connectNative: (host) => api.runtime.connectNative(host),
      browser: detectBrowser(),
      extensionVersion: manifestVersion(manifest),
      storageLocal: api.storage.local,
      reload: () => {
        if (typeof api.runtime.reload === "function") api.runtime.reload();
      },
      lastError: () => api.runtime.lastError,
      hostName: HOST_NAME,
    });
    let answered = false;
    try {
      await client.hello();
      answered = true;
    } catch {
      // The helper is not there: stay quiet, and ask again when the worker starts next.
      await api.storage.session.set({ [STARTUP_HELLO_KEY]: false });
    } finally {
      client.disconnect();
    }
    if (answered) await reloadAfterPanel(api);
    return answered;
  } catch {
    // storage or runtime unavailable: stay quiet
    return true;
  }
}

/** Called when the panel's port closes: reload once for a pending extension version. */
export async function reloadAfterPanel(api: ChromeApi): Promise<void> {
  try {
    const stored = await api.storage.local.get([PENDING_RELOAD_KEY, RELOAD_KEY]);
    const pending = stored[PENDING_RELOAD_KEY];
    if (typeof pending !== "string" || !pending) return;
    if (stored[RELOAD_KEY] === pending) {
      await api.storage.local.set({ [PENDING_RELOAD_KEY]: null });
      return;
    }
    await api.storage.local.set({ [RELOAD_KEY]: pending, [PENDING_RELOAD_KEY]: null });
    if (typeof api.runtime.reload === "function") api.runtime.reload();
  } catch {
    // storage is best effort
  }
}

/** Icon click (or its shortcut): open the side panel and tell the panel to save this tab. */
export function registerBackground(api: ChromeApi): void {
  api.action.onClicked.addListener((tab) => {
    if (typeof tab.windowId === "number" && api.sidePanel && typeof api.sidePanel.open === "function") {
      void api.sidePanel.open({ windowId: tab.windowId }).catch((error: unknown) => {
        console.error("Could not open the side panel", error);
      });
    }
    if (typeof tab.id === "number" && typeof tab.windowId === "number") {
      void api.storage.session.set({
        click: { at: Date.now(), tabId: tab.id, windowId: tab.windowId },
      });
    }
  });

  if (api.runtime.onConnect && typeof api.runtime.onConnect.addListener === "function") {
    api.runtime.onConnect.addListener((port) => {
      if (port.name !== "panel") return;
      port.onDisconnect.addListener(() => {
        void reloadAfterPanel(api);
      });
    });
  }

  // One hello per browser start: onInstalled, onStartup, and the service-worker start
  // fallback all share one promise and one storage.session mark (Search may skip onInstalled).
  let helloStarted: Promise<void> | null = null;
  const helloOnce = (): void => {
    helloStarted ??= (async () => {
      for (let left = HELLO_RETRIES; !(await startupHello(api)) && left > 0; left--) {
        await new Promise((resolve) => setTimeout(resolve, HELLO_RETRY_MS));
      }
    })();
    void helloStarted;
  };
  api.runtime.onInstalled?.addListener(helloOnce);
  api.runtime.onStartup?.addListener(helloOnce);
  helloOnce();
}

if (typeof chrome !== "undefined" && chrome?.action?.onClicked) {
  registerBackground(chrome);
}

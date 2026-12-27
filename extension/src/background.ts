import type { ChromeApi } from "./chrome";
import { PENDING_RELOAD_KEY, RELOAD_KEY } from "./reload";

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
}

if (typeof chrome !== "undefined" && chrome?.action?.onClicked) {
  registerBackground(chrome);
}

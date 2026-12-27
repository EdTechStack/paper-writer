import type { ChromeApi } from "./chrome";

/** Icon click (or its shortcut): open the side panel and tell the panel to save this tab. */
export function registerBackground(api: ChromeApi): void {
  api.action.onClicked.addListener((tab) => {
    if (typeof tab.windowId === "number" && api.sidePanel && typeof api.sidePanel.open === "function") {
      void api.sidePanel.open({ windowId: tab.windowId }).catch((error: unknown) => {
        console.error("Could not open the side panel", error);
      });
    }
    if (typeof tab.id === "number") {
      void api.storage.session.set({ click: { at: Date.now(), tabId: tab.id } });
    }
  });
}

if (typeof chrome !== "undefined" && chrome?.action?.onClicked) {
  registerBackground(chrome);
}

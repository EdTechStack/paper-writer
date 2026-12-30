import type { Bootstrap, BrowserConnection, BrowserConnections } from "~/ipc/client";

export const NOW = "2026-11-05T13:36:00Z";

export function connection(id: BrowserConnection["id"], over: Partial<BrowserConnection> = {}): BrowserConnection {
  const defaults: Record<BrowserConnection["id"], BrowserConnection> = {
    chrome: {
      id: "chrome",
      name: "Chrome",
      state: "not-connected",
      last_seen: null,
      extensions_address: "chrome://extensions",
      folder_name: "Paper Writer for Chrome",
    },
    edge: {
      id: "edge",
      name: "Edge",
      state: "not-connected",
      last_seen: null,
      extensions_address: "edge://extensions",
      folder_name: "Paper Writer for Edge",
    },
    search: {
      id: "search",
      name: "Search",
      state: "not-connected",
      last_seen: null,
      extensions_address: null,
      folder_name: "Paper Writer for Search",
    },
  };
  return { ...defaults[id], ...over };
}

export function connections(list: BrowserConnection[], move_app_first = false): BrowserConnections {
  return { move_app_first, browsers: list };
}

export function bootstrapFixture(over: Partial<Bootstrap> = {}): Bootstrap {
  return {
    profile: { name: "Lena Hoffmann" },
    settings: {},
    shortcuts: {},
    default_typst_version: "0.15.1",
    recent_project: null,
    components: { components: [], latest_typst: "0.15.1", typst_ready: false, offline: false },
    github: null,
    demo: true,
    screen: null,
    frozen_now: NOW,
    app_version: "0.10.0",
    platform: "macos",
    default_folder: "~/Thesis",
    ...over,
  };
}

/** The small part of the Chrome extension API this extension uses. Search fills the same API in. */

export interface StorageChange {
  oldValue?: unknown;
  newValue?: unknown;
}

export interface StorageArea {
  get(keys?: string | string[] | Record<string, unknown> | null): Promise<Record<string, unknown>>;
  set(items: Record<string, unknown>): Promise<void>;
}

export interface StorageAreaWithChanges extends StorageArea {
  onChanged: { addListener(listener: (changes: Record<string, StorageChange>) => void): void };
}

export interface Tab {
  id?: number;
  windowId?: number;
  active?: boolean;
  url?: string;
  title?: string;
  status?: string;
  openerTabId?: number;
}

export interface ScriptInjection {
  target: { tabId: number };
  func: (...args: never[]) => unknown;
  args?: unknown[];
}

export interface ChromePort {
  name?: string;
  postMessage(message: unknown): void;
  disconnect(): void;
  onMessage: { addListener(listener: (message: unknown) => void): void };
  onDisconnect: { addListener(listener: () => void): void };
}

export interface ChromeApi {
  runtime: {
    connectNative(host: string): ChromePort;
    connect?: (info: { name?: string }) => ChromePort;
    onConnect?: { addListener(listener: (port: ChromePort) => void): void };
    onInstalled?: { addListener(listener: () => void): void };
    onStartup?: { addListener(listener: () => void): void };
    getManifest(): { version: string; version_name?: string };
    reload(): void;
    lastError?: { message?: string };
  };
  tabs: {
    get(tabId: number): Promise<Tab>;
    query(info: { active?: boolean; currentWindow?: boolean }): Promise<Tab[]>;
    onActivated: { addListener(listener: (info: { tabId: number; windowId: number }) => void): void };
    onUpdated: {
      addListener(
        listener: (tabId: number, change: { status?: string; url?: string; title?: string }, tab: Tab) => void,
      ): void;
    };
  };
  scripting: {
    executeScript(injection: ScriptInjection): Promise<Array<{ result?: unknown }>>;
  };
  storage: {
    session: StorageAreaWithChanges;
    local: StorageArea;
  };
  action: {
    onClicked: { addListener(listener: (tab: Tab) => void): void };
  };
  sidePanel: {
    open(options: { windowId: number }): Promise<void>;
  };
}

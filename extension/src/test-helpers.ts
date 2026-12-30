import type { ChromeApi, ChromePort, StorageArea, StorageAreaWithChanges, StorageChange, Tab } from "./chrome";
import type { HelloInfo, Helper } from "./client";
import type { PageData, PdfFetchResult } from "./page";
import { fetchPdfInPage, readPage } from "./page";
import { encodeBase64, type PanelPdf } from "./pdf";
import type { ItemState, PanelProject, SaveRequest } from "./protocol";

export function deferred<T>(): {
  promise: Promise<T>;
  resolve: (value: T | PromiseLike<T>) => void;
  reject: (reason?: unknown) => void;
} {
  let resolve!: (value: T | PromiseLike<T>) => void;
  let reject!: (reason?: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

export function pdfBytes(size = 16): Uint8Array {
  const bytes = new Uint8Array(size);
  bytes.set(new TextEncoder().encode("%PDF-1.4\n"));
  return bytes;
}

export function fakeFile(name: string, bytes: Uint8Array): File {
  return {
    name,
    size: bytes.length,
    arrayBuffer: async () => bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength),
  } as unknown as File;
}

export interface PageSpec {
  title?: string;
  authors?: string[];
  year?: number | null;
  doi?: string | null;
  arxiv?: string | null;
  venue?: string | null;
  pdf?: string | null;
  citation?: boolean;
}

export function pageData(url: string, spec: PageSpec = {}): PageData {
  return {
    type: "text/html",
    href: url,
    referrer: "",
    title: spec.title ?? "Attention Is All You Need",
    authors: spec.authors ?? ["Vaswani, Ashish", "Shazeer, Noam"],
    year: spec.year === undefined ? 2017 : spec.year,
    doi: spec.doi === undefined ? "10.48550/arXiv.1706.03762" : spec.doi,
    arxiv: spec.arxiv === undefined ? "1706.03762" : spec.arxiv,
    venue: spec.venue ?? null,
    pdf: spec.pdf === undefined ? null : spec.pdf,
    ...(spec.citation !== undefined ? { citation: spec.citation } : {}),
  };
}

export interface FakeTab extends Tab {
  page?: PageData;
  readError?: string;
}

export class FakeStorage implements StorageAreaWithChanges {
  readonly map = new Map<string, unknown>();
  private listeners: Array<(changes: Record<string, StorageChange>) => void> = [];

  onChanged = {
    addListener: (listener: (changes: Record<string, StorageChange>) => void): void => {
      this.listeners.push(listener);
    },
  };

  constructor(initial?: Record<string, unknown>) {
    if (initial) for (const [key, value] of Object.entries(initial)) this.map.set(key, value);
  }

  async get(keys?: string | string[] | Record<string, unknown> | null): Promise<Record<string, unknown>> {
    const out: Record<string, unknown> = {};
    if (typeof keys === "string") {
      if (this.map.has(keys)) out[keys] = this.map.get(keys);
    } else if (Array.isArray(keys)) {
      for (const key of keys) if (this.map.has(key)) out[key] = this.map.get(key);
    } else if (keys && typeof keys === "object") {
      for (const [key, fallback] of Object.entries(keys)) out[key] = this.map.has(key) ? this.map.get(key) : fallback;
    } else {
      for (const [key, value] of this.map) out[key] = value;
    }
    return out;
  }

  async set(items: Record<string, unknown>): Promise<void> {
    const changes: Record<string, StorageChange> = {};
    for (const [key, value] of Object.entries(items)) {
      changes[key] = { oldValue: this.map.get(key), newValue: value };
      this.map.set(key, value);
    }
    for (const listener of [...this.listeners]) listener(changes);
  }

  snapshot(): Map<string, unknown> {
    return new Map(this.map);
  }
}

export class FakeConnectedPort implements ChromePort {
  name?: string;
  closed = false;
  onPost?: (message: unknown, port: FakeConnectedPort) => void;
  private messageListeners: Array<(message: unknown) => void> = [];
  private disconnectListeners: Array<() => void> = [];

  constructor(name?: string) {
    this.name = name;
  }

  onMessage = {
    addListener: (listener: (message: unknown) => void): void => {
      this.messageListeners.push(listener);
    },
  };

  onDisconnect = {
    addListener: (listener: () => void): void => {
      this.disconnectListeners.push(listener);
    },
  };

  postMessage(message: unknown): void {
    if (this.closed) throw new Error("Port closed");
    this.onPost?.(message, this);
  }

  emit(message: unknown): void {
    for (const listener of [...this.messageListeners]) listener(message);
  }

  disconnect(): void {
    if (this.closed) return;
    this.closed = true;
    for (const listener of [...this.disconnectListeners]) listener();
  }
}

export class FakeChrome {
  readonly tabsMap = new Map<number, FakeTab>();
  readonly session: FakeStorage;
  readonly local: FakeStorage;
  readonly openedPanels: number[] = [];
  readonly reloads: number[] = [];
  readonly pdfResponses = new Map<string, { status?: number; type?: string | null; bytes?: Uint8Array; error?: string }>();
  readonly actionListeners: Array<(tab: Tab) => void> = [];
  readonly connectListeners: Array<(port: ChromePort) => void> = [];
  readonly connectedPorts: FakeConnectedPort[] = [];
  readonly nativePorts: FakeConnectedPort[] = [];
  readonly installedListeners: Array<() => void> = [];
  readonly startupListeners: Array<() => void> = [];
  connectNativeCalls = 0;
  onNativePort?: (port: FakeConnectedPort) => void;
  readonly activatedListeners: Array<(info: { tabId: number; windowId: number }) => void> = [];
  readonly updatedListeners: Array<
    (tabId: number, change: { status?: string; url?: string; title?: string }, tab: Tab) => void
  > = [];
  manifestVersion = "0.10.0";
  manifestVersionName: string | undefined;
  lastError: { message?: string } | undefined;

  constructor(options: { session?: FakeStorage; tabs?: FakeTab[] } = {}) {
    this.session = options.session ?? new FakeStorage();
    this.local = new FakeStorage();
    this.api = this.buildApi();
    if (options.tabs) {
      for (const tab of options.tabs) {
        this.tabsMap.set(tab.id as number, { status: "complete", windowId: 1, ...tab });
      }
    }
  }

  readonly api: ChromeApi;

  private buildApi(): ChromeApi {
    return {
    runtime: {
      connectNative: () => {
        this.connectNativeCalls++;
        if (!this.onNativePort) {
          throw new Error("Specified native messaging host not found.");
        }
        const port = new FakeConnectedPort("native");
        this.nativePorts.push(port);
        this.onNativePort(port);
        return port;
      },
      connect: (info: { name?: string }) => {
        const port = new FakeConnectedPort(info?.name);
        this.connectedPorts.push(port);
        for (const listener of [...this.connectListeners]) listener(port);
        return port;
      },
      onConnect: {
        addListener: (listener) => {
          this.connectListeners.push(listener);
        },
      },
      onInstalled: {
        addListener: (listener) => {
          this.installedListeners.push(listener);
        },
      },
      onStartup: {
        addListener: (listener) => {
          this.startupListeners.push(listener);
        },
      },
      getManifest: () => ({
        version: this.manifestVersion,
        ...(this.manifestVersionName ? { version_name: this.manifestVersionName } : {}),
      }),
      reload: () => {
        this.reloads.push(Date.now());
      },
      get lastError(): { message?: string } | undefined {
        return undefined;
      },
    },
    tabs: {
      get: async (tabId) => {
        const tab = this.tabsMap.get(tabId);
        if (!tab) throw new Error("No tab with id");
        return tab;
      },
      query: async () => [...this.tabsMap.values()].filter((tab) => tab.active),
      onActivated: {
        addListener: (listener) => {
          this.activatedListeners.push(listener);
        },
      },
      onUpdated: {
        addListener: (listener) => {
          this.updatedListeners.push(listener);
        },
      },
    },
    scripting: {
      executeScript: async (injection) => {
        const tab = this.tabsMap.get(injection.target.tabId);
        if (!tab) throw new Error("No tab with id");
        if (injection.func === fetchPdfInPage) {
          const url = String(injection.args?.[0] ?? "");
          const response = this.pdfResponses.get(url);
          if (!response) return [{ result: { error: "Failed to fetch" } }];
          const result: PdfFetchResult = {
            status: response.status ?? 200,
            type: response.type ?? "application/pdf",
            data: response.bytes ? encodeBase64(response.bytes) : "",
            error: response.error,
          };
          return [{ result }];
        }
        if (injection.func === readPage) {
          if (tab.readError) throw new Error(tab.readError);
          return [{ result: tab.page }];
        }
        throw new Error("Unknown injected function");
      },
    },
    storage: {
      session: this.session,
      local: this.local,
    },
    action: {
      onClicked: {
        addListener: (listener) => {
          this.actionListeners.push(listener);
        },
      },
    },
    sidePanel: {
      open: async (options) => {
        this.openedPanels.push(options.windowId);
      },
    },
    };
  }

  addTab(tab: FakeTab): FakeTab {
    const created: FakeTab = { status: "complete", windowId: 1, ...tab };
    this.tabsMap.set(created.id as number, created);
    return created;
  }

  activeTab(): FakeTab | undefined {
    return [...this.tabsMap.values()].find((tab) => tab.active);
  }

  async activate(tabId: number): Promise<void> {
    for (const tab of this.tabsMap.values()) tab.active = tab.id === tabId;
    for (const listener of [...this.activatedListeners]) {
      listener({ tabId, windowId: 1 });
    }
  }

  async updateTab(tabId: number, patch: Partial<FakeTab>, change?: { status?: string; url?: string; title?: string }): Promise<void> {
    const tab = this.tabsMap.get(tabId);
    if (!tab) throw new Error("No tab");
    const derived: { status?: string; url?: string; title?: string } = {};
    if (patch.status !== undefined) derived.status = patch.status;
    if (patch.url !== undefined) derived.url = patch.url;
    if (patch.title !== undefined) derived.title = patch.title;
    Object.assign(tab, patch);
    const info = change ?? derived;
    for (const listener of [...this.updatedListeners]) listener(tabId, info, tab);
  }

  pdfPdfResponse(url: string, bytes: Uint8Array, status = 200, type = "application/pdf"): void {
    this.pdfResponses.set(url, { status, type, bytes });
  }

  reloadedHeartbeat(): void {
    // helper for tests that need to know reload was invoked
  }

  connect(): ChromePort {
    throw new Error("connectNative not used in session tests");
  }

  storageArea(): StorageArea {
    return this.session;
  }
}

export type SaveHandler = (
  request: SaveRequest,
  pdfBytes: Uint8Array | null,
  onItem: ((item: ItemState) => void) | undefined,
  helper: FakeHelper,
) => Promise<ItemState>;

export function makeItem(
  request: SaveRequest,
  pdfBytes: Uint8Array | null,
  existing: ItemState | undefined,
  projects: PanelProject[],
  phase: ItemState["phase"] = "done",
  outcomeOverride?: ItemState["outcome"],
): ItemState {
  const hasPdf = request.pdf !== null || pdfBytes !== null || existing?.pdf === "ok";
  const hasEntry = request.page !== null || request.pasted !== null || existing?.entry === "ok";
  const entry = hasEntry || hasPdf ? "ok" : "missing";
  const pdf = hasPdf ? "ok" : "missing";
  let outcome: ItemState["outcome"];
  if (phase === "working") outcome = null;
  else if (outcomeOverride !== undefined) outcome = outcomeOverride;
  else if (!existing) outcome = "added";
  else if (request.pdf !== null && existing.pdf !== "ok") outcome = "pdf-added";
  else outcome = "already-there";
  const projectId = request.project ?? existing?.project?.id ?? projects[0]?.id ?? null;
  const project = projects.find((p) => p.id === projectId) ?? (projectId ? { id: projectId, title: projectId } : null);
  return {
    item: request.item,
    phase,
    outcome,
    project: phase === "working" ? existing?.project ?? project : project,
    citekey: existing?.citekey ?? "vaswani2017",
    title: request.page?.title ?? existing?.title ?? (request.pasted ? "Pasted paper" : hasPdf ? "PDF paper" : "Paper"),
    authors_short: existing?.authors_short ?? "Vaswani, Shazeer, et al.",
    year: request.page?.year ?? existing?.year ?? 2017,
    entry,
    pdf,
    message: null,
  };
}

export class FakeHelper implements Helper {
  onHello?: (hello: HelloInfo) => void;
  helloInfo: HelloInfo = {
    protocol: 1,
    app_version: "0.10.0",
    extension_version: "0.10.0",
    app_running: true,
    projects: [
      { id: "p1", title: "Adaptive Retrieval" },
      { id: "p2", title: "Thesis" },
    ],
    project: "p1",
  };
  helloError: unknown = null;
  helloCalls = 0;
  refreshCalls = 0;
  statusCalls: string[] = [];
  undoCalls: string[] = [];
  moveCalls: Array<{ item: string; project: string }> = [];
  showCalls: Array<string | null> = [];
  showError: unknown = null;
  undoError: unknown = null;
  moveError: unknown = null;
  statusError: unknown = null;
  statusHandler: ((item: string) => Promise<ItemState>) | null = null;
  saveHandler: SaveHandler | null = null;
  saves: Array<{ request: SaveRequest; pdfBytes: Uint8Array | null }> = [];
  items = new Map<string, ItemState>();

  async hello(): Promise<HelloInfo> {
    this.helloCalls++;
    if (this.helloError) throw this.helloError;
    this.onHello?.(this.helloInfo);
    return this.helloInfo;
  }

  async refresh(): Promise<HelloInfo> {
    this.refreshCalls++;
    if (this.helloError) throw this.helloError;
    this.onHello?.(this.helloInfo);
    return this.helloInfo;
  }

  async save(
    request: SaveRequest,
    pdfBytes: Uint8Array | null,
    onItem?: (item: ItemState) => void,
  ): Promise<ItemState> {
    this.saves.push({
      request: JSON.parse(JSON.stringify(request)) as SaveRequest,
      pdfBytes: pdfBytes ? new Uint8Array(pdfBytes) : null,
    });
    if (this.saveHandler) return this.saveHandler(request, pdfBytes, onItem, this);
    this.onHello?.(this.helloInfo);
    const existing = this.items.get(request.item);
    const working = makeItem(request, pdfBytes, existing, this.helloInfo.projects, "working");
    onItem?.(working);
    const final = makeItem(request, pdfBytes, existing, this.helloInfo.projects, "done");
    onItem?.(final);
    this.items.set(request.item, final);
    return final;
  }

  async status(item: string): Promise<ItemState> {
    this.statusCalls.push(item);
    if (this.statusHandler) return this.statusHandler(item);
    if (this.statusError) throw this.statusError;
    const found = this.items.get(item);
    if (!found) throw new Error("Unknown item");
    return found;
  }

  async undo(item: string): Promise<ItemState> {
    this.undoCalls.push(item);
    if (this.undoError) throw this.undoError;
    const existing = this.items.get(item);
    if (!existing) throw new Error("Unknown item");
    const undone: ItemState = { ...existing, phase: "done", outcome: "undone" };
    this.items.set(item, undone);
    return undone;
  }

  async move(item: string, project: string): Promise<ItemState> {
    this.moveCalls.push({ item, project });
    if (this.moveError) throw this.moveError;
    const existing = this.items.get(item);
    if (!existing) throw new Error("Unknown item");
    const found = this.helloInfo.projects.find((p) => p.id === project) ?? { id: project, title: project };
    const moved: ItemState = { ...existing, project: found };
    this.items.set(item, moved);
    return moved;
  }

  async show(item: string | null): Promise<void> {
    this.showCalls.push(item);
    if (this.showError) throw this.showError;
  }
}

export function fakePdfResponse(bytes: Uint8Array, status = 200, type = "application/pdf"): PanelPdf {
  return { status, type, bytes };
}

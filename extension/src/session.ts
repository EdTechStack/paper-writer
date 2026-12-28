import type { ChromeApi, ChromePort, Tab } from "./chrome";
import {
  HOST_NAME,
  HelperClient,
  HelperError,
  PROTOCOL,
  errorMessage,
  isNotFound,
  isWrongVersion,
  type HelloInfo,
  type Helper,
} from "./client";
import { detectBrowser } from "./browser";
import { joinReason, type JoinArticle } from "./join";
import type {
  AppLink,
  FoundPaper,
  PdfProgress,
  PanelSession,
  PanelState,
  PanelView,
} from "./model";
import { arxivFromUrl, doiFromUrl, readPage, type PageData } from "./page";
import {
  MAX_PDF_BYTES,
  fetchPdfFromPage,
  fetchPdfFromPanel,
  fileNameFromUrl,
  findPdf,
  isPdf,
  pdfErrorText,
} from "./pdf";
import type { ItemState, PanelProject, PagePaper, SaveRequest } from "./protocol";
import { makeUlid } from "./ulid";
import {
  MAX_ARXIV_BYTES,
  MAX_AUTHORS,
  MAX_AUTHOR_BYTES,
  MAX_DOI_BYTES,
  MAX_FILE_NAME_BYTES,
  MAX_PASTED_BYTES,
  MAX_SOURCE_URL_BYTES,
  MAX_TITLE_BYTES,
  MAX_URL_BYTES,
  MAX_VENUE_BYTES,
  clipUtf8,
} from "./limits";
import { manifestVersion } from "./version";

export interface Session extends PanelSession {
  /** Resolves when starting up (hello and the first look) is done. */
  readonly ready: Promise<void>;
  /** Resolves when no look, save, status, move, undo or show is in flight. */
  whenIdle(): Promise<void>;
  /** Stops listening to browser events (tests). */
  dispose(): void;
}

export interface SessionOptions {
  helper?: Helper;
  now?: () => number;
  newId?: () => string;
  fetchImpl?: typeof fetch;
  lateRetryMs?: number;
  debounceMs?: number;
  clickFreshMs?: number;
}

type Mode = "loading" | "none" | "page" | "pdf" | "loose";

interface OpenPdf {
  tabId: number;
  url: string;
}

interface Paper {
  key: string;
  id: string | null;
  page: PageData | null;
  displayTitle: string | null;
  url: string | null;
  pageTabId: number | null;
  openPdf: OpenPdf | null;
  pdfBytes: Uint8Array | null;
  pdfFileName: string | null;
  pdfSourceUrl: string | null;
  pdfFromDrop: boolean;
  pdfTriedKey: string | null;
  pdfError: string | null;
  pasted: string | null;
  item: ItemState | null;
  savedOnce: boolean;
  saving: boolean;
  error: string | null;
  sentPage: boolean;
  sentPasted: boolean;
  sentPdf: boolean;
  busy: boolean;
  dirty: boolean;
  undoRequested: boolean;
  moveTo: string | null;
  moveAfterSave: string | null;
  pdfProgress: PdfProgress | null;
  pdfProgressPending: PdfProgress | null;
  progressTimes: number[];
  progressTimer: ReturnType<typeof setTimeout> | null;
}

interface ArticleRef {
  key: string;
  url: string;
  tabId: number | null;
  page: PageData;
}

interface StoredArticle {
  url?: unknown;
  tabId?: unknown;
  page?: unknown;
  itemId?: unknown;
  item?: unknown;
}

/** Drop a plain in-page hash (`#sec3`); keep hash routes (`#/…`, `#!…`). */
function articleUrl(url: string): string {
  const hash = url.indexOf("#");
  if (hash < 0) return url;
  const fragment = url.slice(hash + 1);
  if (fragment.startsWith("/") || fragment.startsWith("!")) return url;
  return url.slice(0, hash);
}

function pageKey(url: string): string {
  return `page:${articleUrl(url)}`;
}

function isItemState(value: unknown): value is ItemState {
  if (!value || typeof value !== "object") return false;
  const item = value as Partial<ItemState>;
  return typeof item.item === "string" && typeof item.phase === "string";
}

function isPageData(value: unknown): value is PageData {
  if (!value || typeof value !== "object") return false;
  const page = value as Partial<PageData>;
  return typeof page.href === "string" && Array.isArray(page.authors);
}

function pageHasEntry(page: PageData): boolean {
  return !!(
    page.doi ||
    page.arxiv ||
    (page.title && (page.authors.length > 0 || page.year !== null))
  );
}

function isPaperPage(page: PageData): boolean {
  return !!(page.doi || page.arxiv || page.pdf || page.authors.length > 0 || page.citation);
}

function looksLikePdfUrl(url: string): boolean {
  return /\.pdf(?:$|[?#])|\/pdf(?:\/|$|[?#])|\/stampPDF(?:\/|$|[?#])|\/pdfft(?:$|[?#])/i.test(url);
}

interface ClickInfo {
  at: number;
  tabId: number;
  windowId: number;
}

function isClickInfo(value: unknown): value is ClickInfo {
  if (!value || typeof value !== "object") return false;
  const click = value as Partial<ClickInfo>;
  return (
    typeof click.at === "number" &&
    typeof click.tabId === "number" &&
    typeof click.windowId === "number"
  );
}

function clickKey(click: ClickInfo): string {
  return `${click.windowId}:${click.tabId}:${click.at}`;
}

const PENDING_SAVE_MS = 60_000;

function plainError(error: unknown): string {
  if (isNotFound(error)) return "Open Paper Writer once, then try again.";
  if (isWrongVersion(error)) return "Restart your browser to finish the update.";
  if (error instanceof HelperError && error.code === "disconnected") {
    return "Paper Writer closed before the paper was saved. Try again.";
  }
  const message = errorMessage(error);
  return message || "Could not save this paper.";
}

export function createSession(api: ChromeApi = chrome, options: SessionOptions = {}): Session {
  return new SessionImpl(api, options);
}

class SessionImpl implements Session {
  readonly ready: Promise<void>;

  private readonly api: ChromeApi;
  private readonly helper: Helper;
  private readonly now: () => number;
  private readonly newId: () => string;
  private readonly fetchImpl: typeof fetch;
  private readonly lateRetryMs: number;
  private readonly debounceMs: number;
  private readonly clickFreshMs: number;

  private readonly papers = new Map<string, Paper>();
  private article: ArticleRef | null = null;
  private mode: Mode = "loading";
  private currentKey: string | null = null;
  private currentJoined = false;
  private turn = 0;
  private lookTimer: ReturnType<typeof setTimeout> | null = null;
  private readonly retried = new Set<string>();
  private readonly consumedClicks = new Set<string>();
  private pendingSave: { tabId: number; at: number } | null = null;
  private ownWindowId: number | null = null;
  private windowIdPromise: Promise<number | null> | null = null;
  private storageLoaded: Promise<void>;
  private resolveStorageLoaded!: () => void;
  private refreshTimer: ReturnType<typeof setInterval> | null = null;
  private panelPort: ChromePort | null = null;
  private readonly domCleanup: Array<() => void> = [];

  private _app: AppLink = "connecting";
  private _projects: PanelProject[] = [];
  private _project: string | null = null;
  private projectPicked = false;
  private _fieldError: string | null = null;
  private snapshot: PanelState;

  private storageReady = false;
  private active = 0;
  private idleWaiters: Array<() => void> = [];

  private readonly listeners: Array<(state: PanelState) => void> = [];
  private disposed = false;

  constructor(api: ChromeApi, options: SessionOptions) {
    this.api = api;
    this.now = options.now ?? (() => Date.now());
    this.newId = options.newId ?? (() => makeUlid(this.now()));
    this.fetchImpl = options.fetchImpl ?? ((input, init) => fetch(input, init));
    this.lateRetryMs = options.lateRetryMs ?? 900;
    this.debounceMs = options.debounceMs ?? 150;
    this.clickFreshMs = options.clickFreshMs ?? 30_000;
    this.storageLoaded = new Promise<void>((resolve) => {
      this.resolveStorageLoaded = resolve;
    });
    const extensionVersion =
      typeof api.runtime.getManifest === "function"
        ? manifestVersion(api.runtime.getManifest())
        : "0.0.0";
    this.helper =
      options.helper ??
      new HelperClient({
        connectNative: (host) => api.runtime.connectNative(host),
        browser: detectBrowser(),
        extensionVersion,
        storageLocal: api.storage.local,
        reload: () => {
          if (typeof api.runtime.reload === "function") api.runtime.reload();
        },
        lastError: () => api.runtime.lastError,
        hostName: HOST_NAME,
        protocol: PROTOCOL,
      });
    this.helper.onHello = (hello) => this.applyHello(hello);
    this.openPanelPort();
    this.attachWindowListeners();
    this.snapshot = this.buildSnapshot();
    this.ready = this.launch(() => this.initialize());
  }

  get state(): PanelState {
    return this.snapshot;
  }

  subscribe(listener: (state: PanelState) => void): () => void {
    this.listeners.push(listener);
    return () => {
      const index = this.listeners.indexOf(listener);
      if (index >= 0) this.listeners.splice(index, 1);
    };
  }

  whenIdle(): Promise<void> {
    if (this.active === 0) return Promise.resolve();
    return new Promise<void>((resolve) => this.idleWaiters.push(resolve));
  }

  dispose(): void {
    this.disposed = true;
    if (this.lookTimer !== null) {
      clearTimeout(this.lookTimer);
      this.lookTimer = null;
    }
    if (this.refreshTimer !== null) {
      clearInterval(this.refreshTimer);
      this.refreshTimer = null;
    }
    for (const paper of this.papers.values()) {
      if (paper.progressTimer !== null) {
        clearTimeout(paper.progressTimer);
        paper.progressTimer = null;
      }
    }
    for (const cleanup of this.domCleanup.splice(0)) cleanup();
    if (this.panelPort) {
      const port = this.panelPort;
      this.panelPort = null;
      try {
        port.disconnect();
      } catch {
        // already gone
      }
    }
    this.resolveStorageLoaded?.();
    this.listeners.length = 0;
  }

  private openPanelPort(): void {
    if (this.panelPort) return;
    const connect = this.api.runtime.connect;
    if (typeof connect !== "function") return;
    try {
      const port = connect.call(this.api.runtime, { name: "panel" });
      port.onDisconnect.addListener(() => {
        if (this.panelPort === port) this.panelPort = null;
      });
      this.panelPort = port;
    } catch {
      // no port; the background simply never hears about this panel
    }
  }

  private attachWindowListeners(): void {
    if (typeof window === "undefined" || typeof document === "undefined") return;
    const onFocus = (): void => {
      if (!this.disposed) this.startRefresh();
    };
    const onVisibility = (): void => {
      if (this.disposed) return;
      if (document.hidden || document.visibilityState === "hidden") return;
      this.startRefresh();
    };
    window.addEventListener("focus", onFocus);
    document.addEventListener("visibilitychange", onVisibility);
    this.domCleanup.push(() => {
      window.removeEventListener("focus", onFocus);
      document.removeEventListener("visibilitychange", onVisibility);
    });
  }

  private launch(fn: () => Promise<void>): Promise<void> {
    this.active++;
    let promise: Promise<void>;
    try {
      promise = Promise.resolve(fn());
    } catch (error) {
      promise = Promise.reject(error);
    }
    return promise
      .catch((error) => {
        if (!this.disposed) {
          this._fieldError = errorMessage(error);
          this.publish();
        }
      })
      .finally(() => {
        this.active--;
        if (this.active === 0) {
          const waiters = this.idleWaiters.splice(0);
          for (const resolve of waiters) resolve();
        }
      });
  }

  private async initialize(): Promise<void> {
    this.registerListeners();
    try {
      const stored = await this.api.storage.session
        .get(["article", "click", "project"])
        .catch((): Record<string, unknown> => ({}));
      if (typeof stored.project === "string") {
        this._project = stored.project;
        this.projectPicked = true;
      }
      if (stored.article && typeof stored.article === "object") {
        this.restoreArticle(stored.article as StoredArticle);
      }
      this.storageReady = true;

      const helloPromise = this.refreshHello();

      let freshTab: number | null = null;
      if (isClickInfo(stored.click)) {
        const tab = await this.takeClick(stored.click);
        if (tab !== null) freshTab = tab;
      }

      if (freshTab !== null) await this.runLook(freshTab, true);
      else await this.runLook();

      if (this.article) {
        const paper = this.papers.get(this.article.key);
        if (paper && paper.id && paper.item) {
          void this.launch(() => this.refreshPaperStatus(paper));
        }
      }
      this.resolveStorageLoaded();
      await helloPromise;
    } finally {
      this.resolveStorageLoaded();
    }
  }

  private restoreArticle(raw: StoredArticle): void {
    if (typeof raw.url !== "string" || !isPageData(raw.page)) return;
    const page = raw.page;
    const url = articleUrl(raw.url);
    const key = pageKey(url);
    const paper = this.getOrCreatePaper(key);
    paper.url = url;
    paper.page = page;
    paper.displayTitle = page.title;
    paper.pageTabId = typeof raw.tabId === "number" ? raw.tabId : null;
    paper.id = typeof raw.itemId === "string" ? raw.itemId : null;
    paper.item = isItemState(raw.item) ? raw.item : null;
    if (paper.item) {
      if (paper.item.phase === "done" || paper.item.phase === "waiting") {
        if (paper.item.outcome === "undone") {
          paper.savedOnce = false;
        } else {
          paper.savedOnce = true;
          paper.sentPage = true;
          paper.sentPdf = paper.item.pdf === "ok";
        }
      } else if (paper.item.phase === "failed") {
        paper.error = paper.item.message ?? "Could not save this paper.";
      }
    }
    this.article = {
      key,
      url,
      tabId: typeof raw.tabId === "number" ? raw.tabId : null,
      page,
    };
  }

  private registerListeners(): void {
    const api = this.api;
    api.tabs.onActivated.addListener((info) => {
      if (this.pendingSave && info.tabId !== this.pendingSave.tabId) {
        if (this.ownWindowId === null || info.windowId === this.ownWindowId) this.pendingSave = null;
      }
      this.scheduleLook();
    });
    api.tabs.onUpdated.addListener((_tabId, change, tab) => {
      if (!tab?.active) return;
      if (change.status !== undefined || change.url !== undefined || change.title !== undefined) {
        this.scheduleLook();
      }
    });
    api.storage.session.onChanged.addListener((changes) => {
      const click = changes.click?.newValue;
      if (!isClickInfo(click)) return;
      void this.launch(async () => {
        await this.storageLoaded;
        if (this.disposed) return;
        const tabId = await this.takeClick(click);
        if (tabId !== null) await this.runLook(tabId, true);
      });
    });
  }

  private getOwnWindowId(): Promise<number | null> {
    if (this.ownWindowId !== null) return Promise.resolve(this.ownWindowId);
    if (this.windowIdPromise) return this.windowIdPromise;
    const promise = this.api.tabs
      .query({ active: true, currentWindow: true })
      .then((tabs) => {
        const id = tabs[0]?.windowId;
        if (typeof id === "number") this.ownWindowId = id;
        if (this.windowIdPromise === promise) this.windowIdPromise = null;
        return typeof id === "number" ? id : null;
      })
      .catch(() => {
        if (this.windowIdPromise === promise) this.windowIdPromise = null;
        return null;
      });
    this.windowIdPromise = promise;
    return promise;
  }

  /** Takes a click only when it belongs to this panel's window; returns the tab to save. */
  private async takeClick(click: ClickInfo): Promise<number | null> {
    const own = await this.getOwnWindowId();
    if (own === null || click.windowId !== own) return null;
    const key = clickKey(click);
    if (this.consumedClicks.has(key)) return null;
    this.consumedClicks.add(key);
    await this.clearClick(click);
    const age = this.now() - click.at;
    if (age < -1000 || age > this.clickFreshMs) return null;
    return click.tabId;
  }

  private async clearClick(click: ClickInfo): Promise<void> {
    try {
      const current = await this.api.storage.session.get("click");
      if (isClickInfo(current.click) && clickKey(current.click) === clickKey(click)) {
        await this.api.storage.session.set({ click: null });
      }
    } catch {
      // storage is best effort
    }
  }

  private scheduleLook(ms: number = this.debounceMs): void {
    if (this.disposed) return;
    if (this.lookTimer !== null) clearTimeout(this.lookTimer);
    this.lookTimer = setTimeout(() => {
      this.lookTimer = null;
      void this.runLook();
    }, ms);
  }

  private runLook(tabId?: number, save = false, ifActive = false, lateRetry = false): Promise<void> {
    return this.launch(() => this.doLook(tabId, save, ifActive, lateRetry));
  }

  private async refreshHello(): Promise<void> {
    this._app = "connecting";
    this.publish();
    try {
      const hello = await this.helper.hello();
      this.applyHello(hello);
    } catch (error) {
      this._app = isWrongVersion(error) ? "wrong-version" : "not-found";
      this.publish();
    }
  }

  private applyHello(hello: HelloInfo): void {
    this._projects = Array.isArray(hello.projects)
      ? hello.projects.map((project) => ({ id: project.id, title: project.title }))
      : [];
    const pickedStillThere =
      this.projectPicked &&
      this._project !== null &&
      this._projects.some((project) => project.id === this._project);
    if (!pickedStillThere) {
      this.projectPicked = false;
      this._project = hello.project ?? null;
    }
    if (hello.protocol !== PROTOCOL) this._app = "wrong-version";
    else this._app = hello.app_running ? "running" : "closed";
    this.publish();
  }

  private startRefresh(): void {
    if (this.disposed) return;
    void this.launch(() => this.refreshApp());
  }

  private async refreshApp(): Promise<void> {
    try {
      const hello = await this.helper.refresh();
      this.applyHello(hello);
      const paper = this.currentPaper();
      if (paper && this.itemNeedsStatus(paper)) {
        await this.refreshPaperStatus(paper);
      }
    } catch (error) {
      this._app = isWrongVersion(error) ? "wrong-version" : "not-found";
      this.publish();
    }
  }

  /** Only asks status; it never starts a save. */
  private async refreshPaperStatus(paper: Paper): Promise<void> {
    if (!paper.id || paper.saving) return;
    try {
      const item = await this.helper.status(paper.id);
      if (paper.saving) return;
      this.applyStatus(paper, item);
      this.publish();
    } catch {
      // keep the restored state until the next refresh
    }
  }

  private itemNeedsStatus(paper: Paper): boolean {
    if (paper.error || paper.saving || !paper.id) return false;
    return paper.item?.phase === "waiting" || paper.item?.phase === "working";
  }

  private currentWaiting(): boolean {
    const paper = this.currentPaper();
    return !!paper && this.itemNeedsStatus(paper);
  }

  private syncRefreshTimer(): void {
    if (this.disposed) {
      if (this.refreshTimer !== null) {
        clearInterval(this.refreshTimer);
        this.refreshTimer = null;
      }
      return;
    }
    const needed = this._app !== "running" || this.currentWaiting();
    if (needed && this.refreshTimer === null) {
      this.refreshTimer = setInterval(() => {
        if (!this.disposed) this.startRefresh();
      }, 5000);
    } else if (!needed && this.refreshTimer !== null) {
      clearInterval(this.refreshTimer);
      this.refreshTimer = null;
    }
  }

  private getOrCreatePaper(key: string): Paper {
    const existing = this.papers.get(key);
    if (existing) return existing;
    const paper: Paper = {
      key,
      id: null,
      page: null,
      displayTitle: null,
      url: null,
      pageTabId: null,
      openPdf: null,
      pdfBytes: null,
      pdfFileName: null,
      pdfSourceUrl: null,
      pdfFromDrop: false,
      pdfTriedKey: null,
      pdfError: null,
      pasted: null,
      item: null,
      savedOnce: false,
      saving: false,
      error: null,
      sentPage: false,
      sentPasted: false,
      sentPdf: false,
      busy: false,
      dirty: false,
      undoRequested: false,
      moveTo: null,
      moveAfterSave: null,
      pdfProgress: null,
      pdfProgressPending: null,
      progressTimes: [],
      progressTimer: null,
    };
    this.papers.set(key, paper);
    return paper;
  }

  private createLoosePaper(title: string | null): Paper {
    const key = `loose:${this.newId()}`;
    const paper = this.getOrCreatePaper(key);
    paper.displayTitle = title;
    this.currentKey = key;
    this.mode = "loose";
    this.currentJoined = false;
    return paper;
  }

  private currentPaper(): Paper | null {
    if (!this.currentKey) return null;
    return this.papers.get(this.currentKey) ?? null;
  }

  private publish(): void {
    if (this.disposed) return;
    this.snapshot = this.buildSnapshot();
    if (this.storageReady) this.persist();
    this.syncRefreshTimer();
    for (const listener of [...this.listeners]) listener(this.snapshot);
  }

  private persist(): void {
    const data: Record<string, unknown> = {
      project: this.projectPicked ? this._project : null,
      article: null,
    };
    if (this.article) {
      const paper = this.papers.get(this.article.key);
      data.article = {
        url: this.article.url,
        tabId: this.article.tabId,
        page: this.article.page,
        itemId: paper?.id ?? null,
        item: paper?.item ?? null,
      };
    }
    try {
      void this.api.storage.session.set(data).catch(() => {});
    } catch {
      // storage is best effort
    }
  }

  private buildSnapshot(): PanelState {
    let view: PanelView;
    if (this.mode === "loading") {
      view = { kind: "loading" };
    } else {
      const paper = this.currentKey ? this.papers.get(this.currentKey) : undefined;
      if (!paper) {
        view = { kind: "none" };
      } else {
        const found = this.foundPaper(paper);
        if (paper.error) {
          view = { kind: "failed", paper: found, message: paper.error };
        } else if (paper.saving) {
          view = {
            kind: "saving",
            paper: found,
            item: paper.item,
            pdf_progress: paper.pdfProgress,
          };
        } else if (paper.item) {
          if (paper.item.phase === "failed") {
            view = {
              kind: "failed",
              paper: found,
              message: paper.item.message ?? "Could not save this paper.",
            };
          } else if (paper.item.phase === "done" || paper.item.phase === "waiting") {
            view = { kind: "saved", paper: found, item: paper.item };
          } else {
            view = {
              kind: "saving",
              paper: found,
              item: paper.item,
              pdf_progress: paper.pdfProgress,
            };
          }
        } else {
          view = { kind: "found", paper: found };
        }
      }
    }
    return {
      app: this._app,
      view,
      projects: this._projects.map((project) => ({ ...project })),
      project: this._project,
      fieldError: this._fieldError,
    };
  }

  private foundPaper(paper: Paper): FoundPaper {
    const page = paper.page;
    const title = page?.title ?? paper.displayTitle ?? paper.item?.title ?? null;
    const authors = page ? [...page.authors] : [];
    const year = page?.year ?? null;
    const hasEntry = page ? pageHasEntry(page) : false;
    let pdf: FoundPaper["pdf"];
    if (this.mode === "pdf" && this.currentKey === paper.key) pdf = "open";
    else if (paper.pdfFromDrop) pdf = "dropped";
    else if (page?.pdf) pdf = "linked";
    else pdf = "none";
    return {
      title,
      authors,
      year,
      hasEntry,
      pdf,
      joined: this.currentKey === paper.key && this.currentJoined,
    };
  }

  private async doLook(
    tabId?: number,
    save = false,
    ifActive = false,
    lateRetry = false,
  ): Promise<void> {
    const my = ++this.turn;
    // Kept until it is used: another look can overtake this one.
    if (save && tabId != null) this.pendingSave = { tabId, at: this.now() };
    let tab: Tab | undefined;
    try {
      if (tabId != null) {
        tab = await this.api.tabs.get(tabId);
      } else {
        const tabs = await this.api.tabs.query({ active: true, currentWindow: true });
        tab = tabs[0];
      }
    } catch {
      return;
    }
    if (my !== this.turn) return;
    if (!tab || typeof tab.id !== "number") {
      this.pendingSave = null;
      this.mode = "none";
      this.currentKey = null;
      this.currentJoined = false;
      this.publish();
      return;
    }
    if (ifActive && tab.active === false) {
      if (this.turn === my) this.turn = my - 1;
      return;
    }

    const now = this.now();
    if (this.pendingSave && this.pendingSave.tabId !== tab.id) this.pendingSave = null;
    if (this.pendingSave && now - this.pendingSave.at > PENDING_SAVE_MS) this.pendingSave = null;

    const tabUrl = tab.url ?? "";
    const pdfHint = looksLikePdfUrl(tabUrl);
    const complete = !tab.status || tab.status === "complete";
    if (!complete && !pdfHint) {
      this.mode = "loading";
      this.currentKey = null;
      this.currentJoined = false;
      this.publish();
      return;
    }
    let page: PageData | null = null;
    if (!(pdfHint && tab.status !== "complete")) {
      try {
        const results = await this.api.scripting.executeScript({ target: { tabId: tab.id }, func: readPage });
        const result = results[0]?.result;
        if (result && typeof result === "object") page = result as PageData;
      } catch {
        page = null;
      }
    }
    if (my !== this.turn) return;
    if (ifActive && tab.active === false) {
      if (this.turn === my) this.turn = my - 1;
      return;
    }

    const pendingMatches =
      !!this.pendingSave &&
      this.pendingSave.tabId === tab.id &&
      complete &&
      this.now() - this.pendingSave.at <= PENDING_SAVE_MS;
    const effectiveSave = save || pendingMatches;
    const url = page?.href || tab.url || "";
    const pageAddress = articleUrl(url);
    const pdfTab = page?.type === "application/pdf" || (!page && looksLikePdfUrl(tab.url ?? url));
    const attemptKey = `${tab.id}:${url}`;

    if (pdfTab) {
      const previous = this.article;
      const article: JoinArticle | null = previous
        ? {
            url: previous.url,
            tabId: previous.tabId,
            page: {
              doi: previous.page.doi,
              arxiv: previous.page.arxiv,
              pdf: previous.page.pdf,
            },
          }
        : null;
      const why = joinReason(
        article,
        { id: tab.id, url, openerTabId: tab.openerTabId ?? null },
        page ? { referrer: page.referrer } : null,
      );
      this.retried.delete(attemptKey);
      let paper: Paper;
      if (why && previous) {
        paper = this.getOrCreatePaper(previous.key);
        paper.url = previous.url;
        paper.page = previous.page;
        paper.displayTitle = previous.page.title;
        paper.pageTabId = previous.tabId ?? paper.pageTabId ?? tab.id;
        paper.openPdf = { tabId: tab.id, url };
        this.currentKey = previous.key;
        this.mode = "pdf";
        this.currentJoined = true;
      } else {
        const key = `pdf:${url}`;
        paper = this.getOrCreatePaper(key);
        paper.url = url;
        paper.displayTitle = tab.title?.trim() || fileNameFromUrl(url) || null;
        paper.pageTabId = tab.id;
        paper.openPdf = { tabId: tab.id, url };
        if (!paper.page) {
          const arxiv = arxivFromUrl(url);
          const doi = arxiv ? null : doiFromUrl(url);
          if (arxiv || doi) {
            paper.page = {
              type: "application/pdf",
              href: url,
              referrer: "",
              title: paper.displayTitle,
              authors: [],
              year: null,
              doi,
              arxiv,
              venue: null,
              pdf: null,
            };
          }
        }
        this.currentKey = key;
        this.mode = "pdf";
        this.currentJoined = false;
      }
      this.publish();
      const auto = this.currentJoined && this.shouldAutoAddPdf(paper);
      if (effectiveSave) {
        this.pendingSave = null;
        this.triggerSaveAction(paper);
      } else if (auto) {
        this.triggerSaveAction(paper);
      }
      return;
    }

    if (page && isPaperPage(page)) {
      this.retried.delete(attemptKey);
      const key = pageKey(pageAddress);
      const paper = this.getOrCreatePaper(key);
      paper.url = pageAddress;
      paper.page = page;
      paper.displayTitle = page.title;
      paper.pageTabId = tab.id;
      if (paper.openPdf && paper.openPdf.tabId === tab.id) paper.openPdf = null;
      this.article = { key, url: pageAddress, tabId: tab.id, page };
      this.currentKey = key;
      this.mode = "page";
      this.currentJoined = false;
      this.publish();
      if (effectiveSave) {
        this.pendingSave = null;
        this.triggerSaveAction(paper);
      }
      return;
    }

    if (
      this.article &&
      this.article.tabId === tab.id &&
      this.article.url !== articleUrl(tab.url ?? url)
    ) {
      this.article.tabId = null;
    }
    this.currentKey = null;
    this.currentJoined = false;
    this.mode = "none";
    this.publish();

    const scheduleRetry = /^https?:/i.test(tabUrl) && !this.retried.has(attemptKey);
    if (this.pendingSave && this.pendingSave.tabId === tab.id && (lateRetry || !scheduleRetry)) {
      this.pendingSave = null;
    }
    if (scheduleRetry) {
      this.retried.add(attemptKey);
      const retryTab = tab.id;
      setTimeout(() => {
        if (this.disposed) return;
        if (this.currentKey === null) void this.runLook(retryTab, false, true, true);
      }, this.lateRetryMs);
    }
  }

  private shouldAutoAddPdf(paper: Paper): boolean {
    if (!paper.savedOnce || !paper.item || paper.item.pdf === "ok") return false;
    if (paper.sentPdf || paper.pdfBytes) return false;
    if (!paper.openPdf) return false;
    const source = this.pdfSource(paper);
    if (!source) return false;
    return source.key !== paper.pdfTriedKey;
  }

  private pdfSource(
    paper: Paper,
  ): { url: string; key: string; openTabId: number | null; pageTabId: number | null } | null {
    const notYet = !paper.savedOnce || paper.item?.pdf !== "ok";
    if (paper.openPdf && notYet) {
      return {
        url: paper.openPdf.url,
        key: `open:${paper.openPdf.tabId}:${paper.openPdf.url}`,
        openTabId: paper.openPdf.tabId,
        pageTabId: paper.pageTabId,
      };
    }
    const linked = paper.page?.pdf ?? null;
    if (linked && notYet) {
      return {
        url: linked,
        key: `linked:${linked}`,
        openTabId: null,
        pageTabId: paper.pageTabId,
      };
    }
    return null;
  }

  private kick(paper: Paper): void {
    void this.launch(() => this.pump(paper));
  }

  private clearProgress(paper: Paper): void {
    if (paper.progressTimer !== null) {
      clearTimeout(paper.progressTimer);
      paper.progressTimer = null;
    }
    paper.pdfProgress = null;
    paper.pdfProgressPending = null;
    paper.progressTimes = [];
  }

  private publishProgress(paper: Paper, progress: PdfProgress): void {
    paper.pdfProgressPending = progress;
    this.scheduleProgress(paper);
  }

  private scheduleProgress(paper: Paper): void {
    if (paper.progressTimer !== null) return;
    if (!paper.pdfProgressPending) return;
    const now = this.now();
    const recent = paper.progressTimes.filter((time) => now - time < 1000 && time <= now);
    paper.progressTimes = recent;
    if (recent.length < 5) {
      paper.progressTimes.push(now);
      paper.pdfProgress = paper.pdfProgressPending;
      this.publish();
      return;
    }
    const oldest = recent[0] ?? now;
    const wait = Math.max(1, oldest + 1000 - now);
    paper.progressTimer = setTimeout(() => {
      paper.progressTimer = null;
      if (this.disposed || !paper.saving) return;
      this.scheduleProgress(paper);
    }, wait);
  }

  private async pump(paper: Paper): Promise<void> {
    if (paper.busy) {
      paper.dirty = true;
      return;
    }
    paper.busy = true;
    try {
      for (;;) {
        paper.dirty = false;
        let worked = false;
        try {
          worked = await this.step(paper);
        } catch (error) {
          paper.saving = false;
          paper.error = plainError(error);
          this.noteError(error);
          break;
        }
        if (!worked && !paper.dirty) break;
      }
    } finally {
      paper.busy = false;
      paper.saving = false;
      this.clearProgress(paper);
      this.publish();
    }
  }

  private noteError(error: unknown): void {
    if (isNotFound(error)) this._app = "not-found";
    else if (isWrongVersion(error)) this._app = "wrong-version";
  }

  private async step(paper: Paper): Promise<boolean> {
    if (paper.undoRequested && paper.id) {
      const item = await this.helper.undo(paper.id);
      paper.undoRequested = false;
      paper.item = item;
      if (item.phase === "done" || item.phase === "waiting") {
        if (item.outcome === "undone") paper.savedOnce = false;
      }
      this.publish();
      return true;
    }
    if (paper.moveTo && paper.id) {
      const project = paper.moveTo;
      const item = await this.helper.move(paper.id, project);
      paper.moveTo = null;
      paper.item = item;
      this.publish();
      return true;
    }
    return this.saveStep(paper);
  }

  private applyStatus(paper: Paper, item: ItemState): void {
    paper.item = item;
    if (item.phase === "done" || item.phase === "waiting") {
      if (item.outcome === "undone") {
        paper.savedOnce = false;
      } else {
        paper.savedOnce = true;
        if (paper.page) paper.sentPage = true;
        if (item.pdf === "ok") paper.sentPdf = true;
        paper.error = null;
      }
    } else if (item.phase === "failed") {
      paper.error = item.message ?? "Could not save this paper.";
    }
  }

  private toPagePaper(paper: Paper): PagePaper | null {
    const page = paper.page;
    if (!page) return null;
    const clip = (value: string | null, maxBytes: number): string | null =>
      value === null ? null : clipUtf8(value, maxBytes);
    return {
      url: clipUtf8(paper.url ?? page.href, MAX_URL_BYTES),
      title: clip(page.title, MAX_TITLE_BYTES),
      authors: page.authors
        .slice(0, MAX_AUTHORS)
        .map((author) => clipUtf8(author, MAX_AUTHOR_BYTES)),
      year: page.year,
      doi: clip(page.doi, MAX_DOI_BYTES),
      arxiv: clip(page.arxiv, MAX_ARXIV_BYTES),
      venue: clip(page.venue, MAX_VENUE_BYTES),
    };
  }

  private prepareNewSave(paper: Paper): void {
    if (paper.item?.outcome !== "undone") return;
    paper.id = null;
    paper.item = null;
    paper.savedOnce = false;
    paper.sentPage = false;
    paper.sentPasted = false;
    paper.sentPdf = false;
    paper.pdfTriedKey = null;
    paper.pdfError = null;
    paper.error = null;
    paper.undoRequested = false;
    paper.moveTo = null;
    paper.moveAfterSave = null;
  }

  private triggerSaveAction(paper: Paper): void {
    this.prepareNewSave(paper);
    if (paper.item?.phase === "failed") paper.item = null;
    paper.error = null;
    if (!paper.pdfBytes) {
      paper.pdfTriedKey = null;
      paper.pdfError = null;
    }
    this.kick(paper);
  }

  private async saveStep(paper: Paper): Promise<boolean> {
    if (this._app === "wrong-version") {
      throw new Error("Restart your browser to finish the update.");
    }
    const wantPage = !paper.sentPage && paper.page !== null;
    const wantPasted = !paper.sentPasted && !!paper.pasted;
    let source: { url: string; key: string; openTabId: number | null; pageTabId: number | null } | null =
      null;
    if (!paper.sentPdf && !paper.pdfBytes) {
      source = this.pdfSource(paper);
    }
    const willFetch = !!source && source.key !== paper.pdfTriedKey;
    const preSendPdf = !paper.sentPdf && paper.pdfBytes !== null;
    const hadWork = wantPage || wantPasted || preSendPdf || willFetch;
    if (!hadWork) {
      if (!paper.savedOnce && !paper.page && !paper.pasted && source && !paper.pdfBytes) {
        throw new Error(paper.pdfError ?? "The PDF could not be read.");
      }
      return false;
    }
    paper.saving = true;
    if (willFetch) this.clearProgress(paper);
    this.publish();
    if (willFetch && source) {
      let result: Awaited<ReturnType<typeof findPdf>>;
      try {
        result = await findPdf({
          url: source.url,
          openTabId: source.openTabId,
          pageTabId: source.pageTabId,
          fetchPanel: (url) =>
            fetchPdfFromPanel(url, this.fetchImpl, (progress) => this.publishProgress(paper, progress)),
          fetchPage: (tabId, url) => {
            this.clearProgress(paper);
            if (paper.saving) this.publish();
            return fetchPdfFromPage(this.api, tabId, url);
          },
        });
      } catch (error) {
        this.clearProgress(paper);
        paper.saving = false;
        throw error;
      }
      paper.pdfTriedKey = source.key;
      if (!result.ok || result.how === "page") this.clearProgress(paper);
      if (result.ok) {
        if (paper.pdfError && this._fieldError === paper.pdfError) this._fieldError = null;
        paper.pdfBytes = result.bytes;
        paper.pdfSourceUrl = source.url;
        paper.pdfFileName = paper.pdfFileName ?? fileNameFromUrl(source.url);
        paper.pdfError = null;
        if (result.how === "panel") {
          const pending = paper.pdfProgressPending;
          const total = pending?.total ?? result.bytes.length;
          if (!pending || pending.done !== result.bytes.length || pending.total !== total) {
            this.publishProgress(paper, { done: result.bytes.length, total });
          }
        }
      } else {
        this.clearProgress(paper);
        paper.pdfError = pdfErrorText(result.reason);
        this._fieldError = paper.pdfError;
        this.publish();
      }
    }
    const sendPdf = !paper.sentPdf && paper.pdfBytes !== null;
    if (!wantPage && !wantPasted && !sendPdf) {
      paper.saving = false;
      if (!paper.savedOnce && !paper.page && !paper.pasted && source && !paper.pdfBytes) {
        throw new Error(paper.pdfError ?? "The PDF could not be read.");
      }
      return false;
    }
    const projectId = !paper.savedOnce ? this._project : null;
    paper.id ??= this.newId();
    const itemId = paper.id;
    const pagePaper = wantPage ? this.toPagePaper(paper) : null;
    const pasted = wantPasted ? (paper.pasted ?? null) : null;
    const pdfBytes = sendPdf ? paper.pdfBytes : null;
    const pdfSourceUrl = paper.pdfFromDrop
      ? null
      : (paper.pdfSourceUrl ?? source?.url ?? paper.openPdf?.url ?? paper.page?.pdf ?? null);
    const pdfMeta =
      sendPdf && pdfBytes
        ? {
            file_name: paper.pdfFileName ? clipUtf8(paper.pdfFileName, MAX_FILE_NAME_BYTES) : null,
            source_url: pdfSourceUrl ? clipUtf8(pdfSourceUrl, MAX_SOURCE_URL_BYTES) : null,
            bytes: pdfBytes.length,
          }
        : null;
    const request: SaveRequest = {
      item: itemId,
      project: projectId,
      page: pagePaper,
      pasted,
      pdf: pdfMeta,
    };
    const final = await this.helper.save(request, pdfBytes, (item) => {
      paper.item = item;
      this.publish();
    });
    paper.item = final;
    if (final.phase === "failed") throw new Error(final.message ?? "Could not save this paper.");
    if (wantPage) paper.sentPage = true;
    if (wantPasted) paper.sentPasted = true;
    if (sendPdf) {
      paper.sentPdf = true;
      if (!paper.pdfFromDrop) paper.pdfBytes = null;
    }
    paper.savedOnce = true;
    paper.error = null;
    paper.saving = false;
    if (paper.moveAfterSave) {
      const target = paper.moveAfterSave;
      paper.moveAfterSave = null;
      if (target !== projectId) paper.moveTo = target;
    }
    this.publish();
    return true;
  }

  // ── PanelActions ───────────────────────────────────────────────────────────

  save(): void {
    this._fieldError = null;
    const paper = this.currentPaper();
    if (!paper) {
      this.publish();
      return;
    }
    this.triggerSaveAction(paper);
  }

  retry(): void {
    this._fieldError = null;
    const paper = this.currentPaper();
    if (!paper) {
      this.publish();
      this.startRefresh();
      return;
    }
    paper.error = null;
    if (paper.item?.phase === "failed") paper.item = null;
    if (!paper.pdfBytes) {
      paper.pdfTriedKey = null;
      paper.pdfError = null;
    }
    this.kick(paper);
  }

  undo(): void {
    this._fieldError = null;
    const paper = this.currentPaper();
    if (!paper || !paper.id || !paper.savedOnce || paper.item?.outcome === "undone") {
      this.publish();
      return;
    }
    paper.error = null;
    paper.undoRequested = true;
    this.kick(paper);
  }

  chooseProject(id: string): void {
    this._fieldError = null;
    const paper = this.currentPaper();
    const saved =
      paper &&
      paper.item &&
      (paper.item.phase === "done" || paper.item.phase === "waiting") &&
      paper.item.outcome !== "undone";
    if (paper && saved) {
      paper.error = null;
      paper.moveTo = id;
      this.kick(paper);
      return;
    }
    this._project = id;
    this.projectPicked = true;
    if (paper && paper.busy && !paper.savedOnce) paper.moveAfterSave = id;
    this.publish();
  }

  dropFile(file: File): void {
    void this.launch(() => this.dropFileAsync(file));
  }

  private async dropFileAsync(file: File): Promise<void> {
    this._fieldError = null;
    try {
      if (file.size > MAX_PDF_BYTES) {
        this._fieldError = "This PDF is too big.";
        this.publish();
        return;
      }
      const bytes = new Uint8Array(await file.arrayBuffer());
      if (!isPdf(bytes)) {
        this._fieldError = "This is not a PDF.";
        this.publish();
        return;
      }
      if (bytes.length > MAX_PDF_BYTES) {
        this._fieldError = "This PDF is too big.";
        this.publish();
        return;
      }
      let paper = this.currentPaper();
      if (!paper) paper = this.createLoosePaper(file.name);
      this.prepareNewSave(paper);
      paper.error = null;
      paper.pdfBytes = bytes;
      paper.pdfFileName = file.name;
      paper.pdfSourceUrl = null;
      paper.pdfFromDrop = true;
      paper.openPdf = null;
      paper.pdfTriedKey = null;
      paper.pdfError = null;
      paper.sentPdf = false;
      this.publish();
      this.kick(paper);
    } catch {
      this._fieldError = "The PDF could not be read.";
      this.publish();
    }
  }

  paste(text: string): void {
    const value = clipUtf8(text.trim(), MAX_PASTED_BYTES);
    this._fieldError = null;
    if (!value) {
      this.publish();
      return;
    }
    let paper = this.currentPaper();
    if (!paper) paper = this.createLoosePaper(null);
    this.prepareNewSave(paper);
    paper.error = null;
    paper.pasted = value;
    paper.sentPasted = false;
    this.publish();
    this.kick(paper);
  }

  show(): void {
    this._fieldError = null;
    const paper = this.currentPaper();
    const item =
      paper && paper.id && (paper.item?.phase === "done" || paper.item?.phase === "waiting")
        ? paper.id
        : null;
    void this.launch(async () => {
      try {
        await this.helper.show(item);
        await this.refreshApp();
      } catch (error) {
        this.noteError(error);
        if (!isNotFound(error) && !isWrongVersion(error)) {
          this._fieldError = plainError(error);
        }
        this.publish();
      }
    });
  }
}

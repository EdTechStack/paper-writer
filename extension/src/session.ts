import type { ChromeApi, Tab } from "./chrome";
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
  refreshRequested: boolean;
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

function pageKey(url: string): string {
  return `page:${url}`;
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
  return !!(page.doi || page.arxiv || page.pdf || page.authors.length > 0);
}

function looksLikePdfUrl(url: string): boolean {
  return /\.pdf(?:$|[?#])|\/pdf(?:\/|$|[?#])|\/stampPDF(?:\/|$|[?#])|\/pdfft(?:$|[?#])/i.test(url);
}

function plainError(error: unknown): string {
  if (isNotFound(error)) return "Paper Writer is not there. Open Paper Writer once, then try again.";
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

  private _app: AppLink = "connecting";
  private _projects: PanelProject[] = [];
  private _project: string | null = null;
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
    this.clickFreshMs = options.clickFreshMs ?? 5000;
    const extensionVersion =
      typeof api.runtime.getManifest === "function" ? api.runtime.getManifest().version : "0.0.0";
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
    this.listeners.length = 0;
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
    const stored = await this.api.storage.session
      .get(["article", "click", "project"])
      .catch((): Record<string, unknown> => ({}));
    if (typeof stored.project === "string") this._project = stored.project;
    if (stored.article && typeof stored.article === "object") {
      this.restoreArticle(stored.article as StoredArticle);
    }
    this.storageReady = true;
    this.registerListeners();

    const helloPromise = this.refreshHello();

    let freshTab: number | null = null;
    const click = stored.click as { at?: unknown; tabId?: unknown } | null | undefined;
    if (click && typeof click.at === "number" && typeof click.tabId === "number") {
      const age = this.now() - click.at;
      if (age >= -1000 && age <= this.clickFreshMs) freshTab = click.tabId;
      try {
        await this.api.storage.session.set({ click: null });
      } catch {
        // ignore
      }
    }

    if (freshTab !== null) await this.runLook(freshTab, true);
    else await this.runLook();

    if (this.article) {
      const paper = this.papers.get(this.article.key);
      if (paper && paper.id && paper.item) {
        paper.refreshRequested = true;
        this.kick(paper);
      }
    }
    await helloPromise;
  }

  private restoreArticle(raw: StoredArticle): void {
    if (typeof raw.url !== "string" || !isPageData(raw.page)) return;
    const page = raw.page;
    const key = pageKey(raw.url);
    const paper = this.getOrCreatePaper(key);
    paper.url = raw.url;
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
      url: raw.url,
      tabId: typeof raw.tabId === "number" ? raw.tabId : null,
      page,
    };
  }

  private registerListeners(): void {
    const api = this.api;
    api.tabs.onActivated.addListener(() => this.scheduleLook());
    api.tabs.onUpdated.addListener((_tabId, change, tab) => {
      if (!tab?.active) return;
      if (change.status !== undefined || change.url !== undefined || change.title !== undefined) {
        this.scheduleLook();
      }
    });
    api.storage.session.onChanged.addListener((changes) => {
      const click = changes.click?.newValue as { at?: unknown; tabId?: unknown } | null | undefined;
      if (!click || typeof click.at !== "number" || typeof click.tabId !== "number") return;
      const age = this.now() - click.at;
      if (age < -1000 || age > this.clickFreshMs) return;
      void this.runLook(click.tabId, true);
      try {
        void this.api.storage.session.set({ click: null }).catch(() => {});
      } catch {
        // ignore
      }
    });
  }

  private scheduleLook(ms: number = this.debounceMs): void {
    if (this.disposed) return;
    if (this.lookTimer !== null) clearTimeout(this.lookTimer);
    this.lookTimer = setTimeout(() => {
      this.lookTimer = null;
      void this.runLook();
    }, ms);
  }

  private runLook(tabId?: number, save = false, ifActive = false): Promise<void> {
    return this.launch(() => this.doLook(tabId, save, ifActive));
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
    if (this._project === null || !this._projects.some((project) => project.id === this._project)) {
      this._project = hello.project ?? null;
    }
    if (hello.protocol !== PROTOCOL) this._app = "wrong-version";
    else this._app = hello.app_running ? "running" : "closed";
    this.publish();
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
      refreshRequested: false,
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
    for (const listener of [...this.listeners]) listener(this.snapshot);
  }

  private persist(): void {
    const data: Record<string, unknown> = { project: this._project, article: null };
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
          view = { kind: "saving", paper: found, item: paper.item };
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
            view = { kind: "saving", paper: found, item: paper.item };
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

  private async doLook(tabId?: number, save = false, ifActive = false): Promise<void> {
    const my = ++this.turn;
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

    const tabUrl = tab.url ?? "";
    const pdfHint = looksLikePdfUrl(tabUrl);
    if (tab.status && tab.status !== "complete" && !pdfHint) {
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

    const url = page?.href || tab.url || "";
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
      if (save || auto) this.triggerSaveAction(paper);
      return;
    }

    if (page && isPaperPage(page)) {
      this.retried.delete(attemptKey);
      const key = pageKey(url);
      const paper = this.getOrCreatePaper(key);
      paper.url = url;
      paper.page = page;
      paper.displayTitle = page.title;
      paper.pageTabId = tab.id;
      if (paper.openPdf && paper.openPdf.tabId === tab.id) paper.openPdf = null;
      this.article = { key, url, tabId: tab.id, page };
      this.currentKey = key;
      this.mode = "page";
      this.currentJoined = false;
      this.publish();
      if (save) this.triggerSaveAction(paper);
      return;
    }

    if (this.article && this.article.tabId === tab.id && this.article.url !== (tab.url ?? url)) {
      this.article.tabId = null;
    }
    this.currentKey = null;
    this.currentJoined = false;
    this.mode = "none";
    this.publish();

    if (/^https?:/i.test(tabUrl) && !this.retried.has(attemptKey)) {
      this.retried.add(attemptKey);
      const retryTab = tab.id;
      setTimeout(() => {
        if (this.disposed) return;
        if (this.currentKey === null) void this.runLook(retryTab, false, true);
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
      this.publish();
    }
  }

  private noteError(error: unknown): void {
    if (isNotFound(error)) this._app = "not-found";
    else if (isWrongVersion(error)) this._app = "wrong-version";
  }

  private async step(paper: Paper): Promise<boolean> {
    if (paper.refreshRequested && paper.id) {
      paper.refreshRequested = false;
      try {
        const item = await this.helper.status(paper.id);
        this.applyStatus(paper, item);
      } catch {
        // keep the restored state if the helper is not there right now
      }
      return true;
    }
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
    return {
      url: paper.url ?? page.href,
      title: page.title,
      authors: [...page.authors],
      year: page.year,
      doi: page.doi,
      arxiv: page.arxiv,
      venue: page.venue,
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
      if (source && source.key !== paper.pdfTriedKey) {
        const result = await findPdf({
          url: source.url,
          openTabId: source.openTabId,
          pageTabId: source.pageTabId,
          fetchPanel: (url) => fetchPdfFromPanel(url, this.fetchImpl),
          fetchPage: (tabId, url) => fetchPdfFromPage(this.api, tabId, url),
        });
        paper.pdfTriedKey = source.key;
        if (result.ok) {
          if (paper.pdfError && this._fieldError === paper.pdfError) this._fieldError = null;
          paper.pdfBytes = result.bytes;
          paper.pdfSourceUrl = source.url;
          paper.pdfFileName = paper.pdfFileName ?? fileNameFromUrl(source.url);
          paper.pdfError = null;
        } else {
          paper.pdfError = pdfErrorText(result.reason);
          this._fieldError = paper.pdfError;
          this.publish();
        }
      }
    }
    const sendPdf = !paper.sentPdf && paper.pdfBytes !== null;
    if (!wantPage && !wantPasted && !sendPdf) {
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
    const pdfMeta =
      sendPdf && pdfBytes
        ? {
            file_name: paper.pdfFileName ?? null,
            source_url: paper.pdfFromDrop
              ? null
              : (paper.pdfSourceUrl ?? source?.url ?? paper.openPdf?.url ?? paper.page?.pdf ?? null),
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
    paper.saving = true;
    this.publish();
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
    const value = text.trim();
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

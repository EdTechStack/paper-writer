/**
 * Browser connections on the app side (Issue 14, 21C–21G). One store for the
 * Settings section, the setup sheet, the onboarding card and the small links.
 * `BrowserChanged` from Rust keeps it current; commands keep their errors in
 * the words Rust gave us.
 */
import { createSignal } from "solid-js";
import {
  call,
  commands,
  events,
  type AppError,
  type BrowserConnection,
  type BrowserConnections,
  type BrowserId,
  type Result,
} from "~/ipc/client";
import { t } from "~/i18n";
import { platform } from "~/lib/platform";

export type SheetOptions = { waitHelp?: boolean };
export type SheetState = { browser: BrowserId; opener: HTMLElement | null; waitHelp: boolean };

const [connections, setConnections] = createSignal<BrowserConnections | null>(null);
const [loading, setLoading] = createSignal(false);
const [loadError, setLoadError] = createSignal<string | null>(null);
const [rowErrors, setRowErrors] = createSignal<Partial<Record<BrowserId, string>>>({});
const [busy, setBusy] = createSignal<Partial<Record<BrowserId, boolean>>>({});
const [notices, setNotices] = createSignal<Partial<Record<BrowserId, boolean>>>({});
const [sheet, setSheet] = createSignal<SheetState | null>(null);
const [screenMenu, setScreenMenu] = createSignal<BrowserId | null>(null);

export { connections, loading, loadError, rowErrors, busy, notices, sheet };

let listening: Promise<() => void> | null = null;

/** Subscribe to `BrowserChanged` once (idempotent; safe when a new mock replaces Tauri). */
export function listenBrowserChanged(): void {
  if (listening) return;
  if (typeof window === "undefined" || !("__TAURI_INTERNALS__" in window)) return;
  listening = events.browserChanged
    .listen((e) => applyConnections(e.payload))
    .then((un) => un)
    .catch(() => {
      listening = null;
      return () => {};
    });
}

let revision = 0;

/** Search is macOS only: keep it off the list when the UI previews another system. */
function visibleOnThisPlatform(list: BrowserConnections): BrowserConnections {
  if (platform === "mac") return list;
  return { ...list, browsers: list.browsers.filter((b) => b.id !== "search") };
}

export function applyConnections(list: BrowserConnections): void {
  revision++;
  setConnections(visibleOnThisPlatform(list));
  setLoadError(null);
}

let inFlight: Promise<void> | null = null;

/** Whoever asks while a request is on its way waits for the same answer. */
export function loadConnections(force = false): Promise<void> {
  listenBrowserChanged();
  if (inFlight) return inFlight;
  if (connections() && !force) return Promise.resolve();
  const run = fetchConnections().finally(() => {
    if (inFlight === run) inFlight = null;
  });
  inFlight = run;
  return run;
}

async function fetchConnections(): Promise<void> {
  setLoading(true);
  setLoadError(null);
  const started = revision;
  const r = await call(commands.browserConnections());
  setLoading(false);
  // A BrowserChanged event that arrived meanwhile is newer than this answer.
  if (revision !== started) return;
  if (r.ok) setConnections(visibleOnThisPlatform(r.data));
  else setLoadError(r.error.message);
}

/** Quiet look while the setup waits: the list only changes when the state did. */
export async function checkConnection(id: BrowserId): Promise<void> {
  const started = revision;
  const r = await call(commands.browserConnections());
  if (!r.ok || revision !== started) return;
  if (r.data.browsers.find((b) => b.id === id)?.state !== connectionOf(id)?.state) applyConnections(r.data);
}

function patchConnection(one: BrowserConnection): void {
  const list = connections();
  if (!list) return;
  revision++;
  setConnections({ ...list, browsers: list.browsers.map((b) => (b.id === one.id ? one : b)) });
}

function setBusyFor(id: BrowserId, on: boolean): void {
  setBusy((m) => ({ ...m, [id]: on }));
}

function clearRowError(id: BrowserId): void {
  setRowErrors((m) => {
    if (!m[id]) return m;
    const next = { ...m };
    delete next[id];
    return next;
  });
}

function setRowError(id: BrowserId, message: string): void {
  setRowErrors((m) => ({ ...m, [id]: message }));
}

export function rowError(id: BrowserId): string | null {
  return rowErrors()[id] ?? null;
}

export function isBusy(id: BrowserId): boolean {
  return !!busy()[id];
}

export function connectionOf(id: BrowserId): BrowserConnection | undefined {
  return connections()?.browsers.find((b) => b.id === id);
}

/** Sheet asks for the current connection from the store: `BrowserChanged` updates it. */
export function sheetConnection(): BrowserConnection | undefined {
  const s = sheet();
  return s ? connectionOf(s.browser) : undefined;
}

export function openSheet(browser: BrowserId, opener: HTMLElement | null = null, opts: SheetOptions = {}): void {
  listenBrowserChanged();
  setSheet({ browser, opener, waitHelp: !!opts.waitHelp });
  if (!connections()) void loadConnections();
}

export function closeSheet(): void {
  const s = sheet();
  setSheet(null);
  if (!s?.opener) return;
  queueMicrotask(() => {
    const opener = s.opener!;
    if (opener.isConnected) {
      opener.focus({ preventScroll: true });
      return;
    }
    // The row may have turned into its connected menu while the sheet was open.
    const row = document.querySelector<HTMLElement>(`[data-browser-row="${s.browser}"]`);
    const fallback = row?.querySelector<HTMLElement>("button:not([disabled])");
    fallback?.focus({ preventScroll: true });
  });
}

/** "Connect" / "Set up again": write the connection, keep errors in the row, open the sheet. */
export async function connectBrowser(
  browser: BrowserId,
  opener: HTMLElement | null = null,
): Promise<Result<BrowserConnection>> {
  listenBrowserChanged();
  clearRowError(browser);
  setBusyFor(browser, true);
  const r = await call(commands.browserConnect(browser));
  setBusyFor(browser, false);
  if (!r.ok) {
    setRowError(browser, r.error.message);
    return r;
  }
  patchConnection(r.data);
  setNotices((m) => {
    if (!m[browser]) return m;
    const next = { ...m };
    delete next[browser];
    return next;
  });
  openSheet(browser, opener);
  return r;
}

export async function disconnectBrowser(browser: BrowserId): Promise<Result<BrowserConnection>> {
  clearRowError(browser);
  setBusyFor(browser, true);
  const r = await call(commands.browserDisconnect(browser));
  setBusyFor(browser, false);
  if (!r.ok) {
    setRowError(browser, r.error.message);
    return r;
  }
  patchConnection(r.data);
  setNotices((m) => ({ ...m, [browser]: true }));
  return r;
}

/** Continue setup on a waiting row: just reopen the sheet. */
export function continueSetup(browser: BrowserId, opener: HTMLElement | null = null): void {
  clearRowError(browser);
  openSheet(browser, opener);
}

export function setDisconnectedNotice(browser: BrowserId): void {
  setNotices((m) => ({ ...m, [browser]: true }));
}

export function clearNotices(): void {
  setNotices({});
}

export function requestRowMenu(browser: BrowserId): void {
  setScreenMenu(browser);
}

export function consumeRowMenu(): BrowserId | null {
  const b = screenMenu();
  if (b) setScreenMenu(null);
  return b;
}

/** First browser the small links set up: the first installed one in the fixed order. */
export function linkBrowser(): BrowserConnection | undefined {
  return connections()?.browsers[0];
}

/**
 * "Save from your browser" (empty library, Add Paper footer). Connect the first
 * installed browser when setup has not started, else show where it stands.
 */
export async function openSetupFromLink(opener: HTMLElement | null = null): Promise<Result<BrowserConnection | null>> {
  listenBrowserChanged();
  // An empty list is asked for again: a browser may have been installed since.
  if (!connections()?.browsers.length) await loadConnections(true);
  if (loadError()) return { ok: false, error: { kind: "Internal", message: loadError()!, detail: null } as AppError };
  const b = linkBrowser();
  if (!b) {
    return { ok: false, error: { kind: "NotFound", message: t("browser.section.noBrowser"), detail: null } as AppError };
  }
  if (b.state === "not-connected" || b.state === "silent") {
    const r = await connectBrowser(b.id, opener);
    return r.ok ? { ok: true, data: r.data } : r;
  }
  openSheet(b.id, opener);
  return { ok: true, data: b };
}

/** Test seam: forget cached connections, notices and listeners. */
export function resetBrowserStoreForTests(): void {
  revision++;
  setConnections(null);
  setLoading(false);
  setLoadError(null);
  setRowErrors({});
  setBusy({});
  setNotices({});
  setSheet(null);
  setScreenMenu(null);
  listening = null;
  inFlight = null;
}

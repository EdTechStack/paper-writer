/**
 * New Project sample pages (Issue 11 §8, N4): requests `newProjectPreview` for the
 * current answers. Newest request wins, the old pages stay until the new ones
 * are there, and closing the route stops the warm engine and scratch. Typst
 * answers at once; LaTeX answers with ready-made pages and builds the real ones after.
 */
import { createSignal } from "solid-js";
import { call, commands, type NewProjectPreview, type Result } from "~/ipc/client";
import { schemeUrl } from "~/ipc/scheme";
import { installsFrozen } from "./installs";
import { previewParams } from "./model";
import { flowAnswers, flowCtx } from "./store";

/** The pages on screen and the template they belong to. */
export type ShownPreview = NewProjectPreview & { template: string };

const [preview, setPreview] = createSignal<ShownPreview | null>(null);
const [loading, setLoading] = createSignal(false);
/** LaTeX builds the pages of the current answers (some seconds). */
const [building, setBuilding] = createSignal(false);
const [error, setError] = createSignal<string | null>(null);
const [errorDetail, setErrorDetail] = createSignal<string | null>(null);
/** Bumps whenever a new picture is shown (measures click → new page). */
const [version, setVersion] = createSignal(0);

export const flowPreview = preview;
export const flowPreviewLoading = loading;
export const flowPreviewBuilding = building;
export const flowPreviewError = error;
export const flowPreviewErrorDetail = errorDetail;
export const flowPreviewVersion = version;

/** Quick clicks through fonts start one LaTeX build, not one each. */
const BUILD_DELAY_MS = 400;

let seq = 0;
let active = false;
let timer: ReturnType<typeof setTimeout> | undefined;
let lastKey: string | null = null;

/** Pixels per pt of a page shown whole; the viewer asks for more when it is zoomed. */
export const STILL_SCALE = 2;

/** Picture of a sample page. Live Typst pages are vector and ignore `scale`. */
export const samplePageUrl = (page: number, hash: string, scale: number): string =>
  schemeUrl("twpreview", `new-project/${page}.svg?h=${hash}&s=${Math.min(6, Math.max(STILL_SCALE, Math.ceil(scale)))}`);

/** 0-based page of a named place (`title`, `contents`, `chapter` or a part key). */
export const markedPage = (pv: Pick<NewProjectPreview, "marks">, key: string): number | undefined =>
  pv.marks.find((m) => m.key === key)?.page;

/** Load the pages shown without the viewer first, so the swap never shows an empty box. */
function preload(src: string): Promise<void> {
  return new Promise((resolve) => {
    if (typeof Image === "undefined") {
      resolve();
      return;
    }
    const img = new Image();
    const timer = setTimeout(resolve, 2000);
    const finish = () => {
      clearTimeout(timer);
      resolve();
    };
    img.onload = finish;
    img.onerror = finish;
    img.src = src;
    if (typeof img.decode === "function") img.decode().then(finish, finish);
    else finish();
  });
}

async function preloadPages(pv: NewProjectPreview): Promise<void> {
  const pages = new Set([markedPage(pv, "title") ?? 0, markedPage(pv, "contents") ?? 1]);
  await Promise.all([...pages].filter((i) => pv.pages[i]).map((i) => preload(samplePageUrl(i, pv.pages[i]!.hash, STILL_SCALE))));
}

const sleep = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms));

/** Ask for the pages of the current answers. Safe to call on every change: the newest wins. */
export async function refreshPreview(): Promise<void> {
  const c = flowCtx();
  const a = flowAnswers();
  if (!c || !a) return;
  const params = previewParams(a, c);
  const mine = ++seq;
  if (!params) {
    setPreview(null);
    setLoading(false);
    setBuilding(false);
    setError(null);
    setErrorDetail(null);
    return;
  }
  active = true;
  const template = `${params.template_id}:${params.template_variant ?? ""}`;
  /** `false` when a newer request took over or this one failed. */
  const show = async (r: Result<NewProjectPreview>, keep = false): Promise<boolean> => {
    if (mine !== seq) return false;
    if (!r.ok) {
      if (r.error.kind !== "Cancelled") {
        setError(r.error.message);
        setErrorDetail(r.error.detail ?? null);
      }
      return false;
    }
    if (!keep) {
      await preloadPages(r.data);
      if (mine !== seq) return false;
      setPreview({ ...r.data, template });
      setVersion((v) => v + 1);
    }
    setError(null);
    setErrorDetail(null);
    return true;
  };
  setLoading(true);
  let r = await call(commands.newProjectPreview(params, false));
  const pending = () => r.ok && r.data.building && !installsFrozen();
  // The last real pages of this template stay while LaTeX builds the next ones.
  let shown = await show(r, pending() && !!preview()?.live && preview()?.template === template);
  if (mine !== seq) return;
  setBuilding(shown && pending());
  if (shown && pending()) await sleep(BUILD_DELAY_MS);
  // LaTeX answers twice: a quick pass with the new look, then the complete pages.
  while (shown && pending() && mine === seq) {
    r = await call(commands.newProjectPreview(params, true));
    shown = await show(r);
  }
  if (mine !== seq) return;
  setBuilding(false);
  setLoading(false);
}

/** True when two preview payloads differ only in the title (debounce typing). */
export function titleOnlyChange(prevKey: string, nextKey: string): boolean {
  try {
    const prev = JSON.parse(prevKey) as Record<string, unknown>;
    const next = JSON.parse(nextKey) as Record<string, unknown>;
    if (prev.title === next.title) return false;
    const rest = (obj: Record<string, unknown>) => {
      const copy = { ...obj };
      delete copy.title;
      return JSON.stringify(copy);
    };
    return rest(prev) === rest(next);
  } catch {
    return false;
  }
}

/**
 * Follow an answer change: immediate for clicks, a short debounce while the
 * title is typed so one letter never sends one request.
 */
export function schedulePreview(key: string | null): void {
  if (timer) {
    clearTimeout(timer);
    timer = undefined;
  }
  if (!key) {
    lastKey = key;
    return;
  }
  const prev = lastKey;
  lastKey = key;
  const delay = prev !== null && titleOnlyChange(prev, key) ? 180 : 0;
  if (delay === 0) {
    void refreshPreview();
  } else {
    timer = setTimeout(() => {
      timer = undefined;
      void refreshPreview();
    }, delay);
  }
}

/** Leaving the route: stop the warm engine and remove the scratch folder. */
export async function closePreview(): Promise<void> {
  seq++;
  if (timer) {
    clearTimeout(timer);
    timer = undefined;
  }
  lastKey = null;
  setLoading(false);
  setBuilding(false);
  if (!active) return;
  active = false;
  await call(commands.newProjectPreviewClose());
}

/** Test hook. */
export function resetPreviewForTests(): void {
  seq++;
  active = false;
  if (timer) {
    clearTimeout(timer);
    timer = undefined;
  }
  lastKey = null;
  setPreview(null);
  setLoading(false);
  setBuilding(false);
  setError(null);
  setErrorDetail(null);
  setVersion(0);
}

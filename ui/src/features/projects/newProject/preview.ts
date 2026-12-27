/**
 * New Project live page (Issue 11 §8, N4): requests `newProjectPreview` for the
 * current answers. Newest request wins, the old picture stays until the new
 * one has decoded, and closing the route stops the warm engine and scratch.
 */
import { createSignal } from "solid-js";
import { call, commands, type NewProjectPreview, type NewProjectPreviewPage } from "~/ipc/client";
import { previewParams } from "./model";
import { flowAnswers, flowCtx } from "./store";

const [preview, setPreview] = createSignal<NewProjectPreview | null>(null);
const [loading, setLoading] = createSignal(false);
const [error, setError] = createSignal<string | null>(null);
/** Bumps whenever a new picture is shown (measures click → new page). */
const [version, setVersion] = createSignal(0);

export const flowPreview = preview;
export const flowPreviewLoading = loading;
export const flowPreviewError = error;
export const flowPreviewVersion = version;

let seq = 0;
let active = false;

/** Preload the page images so the swap never shows an empty box. */
function preload(src: string): Promise<void> {
  return new Promise((resolve) => {
    if (typeof Image === "undefined") {
      resolve();
      return;
    }
    const img = new Image();
    let done = false;
    const finish = () => {
      if (done) return;
      done = true;
      clearTimeout(timer);
      resolve();
    };
    const timer = setTimeout(finish, 2000);
    img.onload = finish;
    img.onerror = finish;
    img.src = src;
    if (typeof img.decode === "function") {
      img.decode().then(finish, finish);
    } else {
      finish();
    }
  });
}

async function preloadPages(pages: readonly NewProjectPreviewPage[]): Promise<void> {
  await Promise.all(pages.map((p) => preload(p.image)));
}

/** Request a page picture for the current answers. Safe to call on every change. */
export async function refreshPreview(): Promise<void> {
  const c = flowCtx();
  const a = flowAnswers();
  if (!c || !a) return;
  const params = previewParams(a, c);
  if (!params) {
    setPreview(null);
    return;
  }
  active = true;
  const mine = ++seq;
  setLoading(true);
  const r = await call(commands.newProjectPreview(params));
  if (mine !== seq) return;
  if (r.ok) {
    await preloadPages(r.data.pages);
    if (mine !== seq) return;
    setPreview(r.data);
    setError(null);
    setVersion((v) => v + 1);
  } else if (r.error.kind !== "Cancelled") {
    setError(r.error.message);
  }
  if (mine === seq) setLoading(false);
}

/** Leaving the route: stop the warm engine and remove the scratch folder. */
export async function closePreview(): Promise<void> {
  seq++;
  setLoading(false);
  if (!active) return;
  active = false;
  await call(commands.newProjectPreviewClose());
}

/** Test hook. */
export function resetPreviewForTests(): void {
  seq++;
  active = false;
  setPreview(null);
  setLoading(false);
  setError(null);
  setVersion(0);
}

/**
 * Preview deep links:
 *   03C                    the preview window (Paper 03C "Preview Window" node). `--snapshot` captures only
 *                          the main webview, so the main window renders the window's UI (the same
 *                          `PreviewWindow` component the real window mounts) in a 720×900 frame at the
 *                          top-left; compare the PNG's top-left 1152×1440 px (1.6×) with the 03C node.
 *   03G                    Manuscript pane: a sentence selected on page 23 + the one-time hint pill
 *   preview-gallery        03A pane with the cursor-sync bar + 04A spread with a field overlay (demo pages)
 *   preview-gallery-stale  03E pane (grey bar, "Showing last successful build") + the window variant with zoom
 *   preview-perf           types 80 characters into chapter 3 of the demo thesis (one every 120 ms)
 *                          and logs keystroke → visible preview latency (`perfProbe`, §10) as a warning
 */
import { createSignal, lazy, Show } from "solid-js";
import { Portal } from "solid-js/web";
import { perfProbe, previewNav } from "~/features/write/seams";
import { whenManuscript, type ManuscriptApi } from "~/features/write/manuscriptApi";
import { writeSession } from "~/features/write/session";
import { registerOverlay } from "~/shell/slots";
import { registerScreen, type ScreenContext } from "~/shell/screens";
import s from "./Gallery.module.css";

const sleep = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));
const CHAPTER = "chapters/03-retrieval.typ";

/** Frame gaps (ms) while `run` is in flight; the ticker keeps a rAF loop going. */
async function measureFrames(run: () => Promise<void>): Promise<number[]> {
  const gaps: number[] = [];
  let last = performance.now();
  let on = true;
  const tick = () => {
    const now = performance.now();
    gaps.push(now - last);
    last = now;
    if (on) requestAnimationFrame(tick);
  };
  requestAnimationFrame(tick);
  try {
    await run();
  } finally {
    on = false;
  }
  return gaps;
}

function frameStats(gaps: readonly number[]) {
  const sorted = [...gaps].sort((a, b) => a - b);
  const q = (p: number) => (sorted.length ? sorted[Math.min(sorted.length - 1, Math.floor(p * sorted.length))]! : 0);
  return { n: sorted.length, p50: q(0.5), p95: q(0.95), max: sorted[sorted.length - 1] ?? 0 };
}

/** 03G: the selected sentence ("… at inference time [9]." in the design; the citation number depends on the style). */
export const SELECTED_SENTENCE = /Retrieval-augmented models address this by conditioning on passages fetched at inference time[^.]*\./;

async function until(cond: () => boolean, timeoutMs: number) {
  const start = performance.now();
  while (!cond() && performance.now() - start < timeoutMs) await sleep(32);
  return cond();
}

export type GalleryKind = "fresh" | "stale";
const [gallery, setGallery] = createSignal<GalleryKind | null>(null);
const [windowScreen, setWindowScreen] = createSignal<string | null>(null);

const Gallery = lazy(() => import("./Gallery"));
const PreviewWindow = lazy(() => import("./window").then((m) => ({ default: m.PreviewWindow })));

function GalleryHost() {
  return (
    <Show when={gallery()} keyed>
      {(kind) => <Gallery kind={kind} />}
    </Show>
  );
}

/** 03C in the main webview: the preview window's UI in a 720×900 frame. */
function WindowScreenHost() {
  return (
    <Show when={windowScreen()} keyed>
      {(pid) => (
        <Portal>
          <div class={s.windowScreen}>
            <div class={s.windowFrame}>
              <PreviewWindow projectId={pid} persist={false} />
            </div>
          </div>
        </Portal>
      )}
    </Show>
  );
}

const manuscriptRoute = (ctx: ScreenContext) => ({ kind: "project" as const, projectId: ctx.mainProject?.id ?? "demo", view: "manuscript" as const });

/** Chapter 3 in the editor, the preview pane, the cursor in the paragraph on page 23 (sync bar), first build done. */
async function openChapter(ctx: ScreenContext): Promise<ManuscriptApi | null> {
  const pid = ctx.mainProject?.id;
  const api = pid ? await whenManuscript(pid) : null;
  if (!api || !pid) return null;
  api.setPane("preview");
  api.open(CHAPTER);
  await until(() => api.fileLoaded(CHAPTER) && !!api.view() && !!writeSession(pid).compile(), 15000);
  const view = api.view();
  if (view && view.state.doc.lines >= 24) {
    const line = view.state.doc.line(24);
    const i = line.text.indexOf("@asa");
    api.reveal({ path: CHAPTER, offset: i >= 0 ? line.from + i + 4 : line.to, center: false });
  }
  await sleep(300);
  return api;
}

/** Draw the current selection's rects as `--c-editor-selection` boxes into their page frames (snapshots only). */
function mirrorSelection() {
  const sel = getSelection();
  if (!sel?.rangeCount) return;
  const r = sel.getRangeAt(0);
  const frame = (r.startContainer.parentElement ?? null)?.closest<HTMLElement>("[data-page]");
  if (!frame) return;
  const f = frame.getBoundingClientRect();
  // One box per line (the per-word rects overlap).
  const lines: { left: number; right: number; top: number; height: number }[] = [];
  for (const b of r.getClientRects()) {
    if (b.width < 0.5 || b.height < 0.5) continue;
    const l = lines.find((x) => Math.abs(x.top + x.height / 2 - (b.top + b.height / 2)) < x.height / 2);
    if (l) {
      const bottom = Math.max(l.top + l.height, b.bottom);
      l.left = Math.min(l.left, b.left);
      l.right = Math.max(l.right, b.right);
      l.top = Math.min(l.top, b.top);
      l.height = bottom - l.top;
    } else lines.push({ left: b.left, right: b.right, top: b.top, height: b.height });
  }
  for (const b of lines) {
    const box = document.createElement("div");
    box.dataset.selectionMirror = "";
    Object.assign(box.style, {
      position: "absolute",
      left: `${b.left - f.left}px`,
      top: `${b.top - f.top}px`,
      width: `${b.right - b.left}px`,
      height: `${b.height}px`,
      background: "var(--c-editor-selection)",
      pointerEvents: "none",
    });
    frame.append(box);
  }
}

/** Type three sentences into chapter 3 at normal speed; returns the frame gaps during typing. */
async function typeSentences(api: ManuscriptApi): Promise<{ gaps: number[]; chars: number }> {
  const view = api.view();
  if (!view || view.state.doc.lines < 24) return { gaps: [], chars: 0 };
  perfProbe.reset();
  const text = " We follow Abernathy for this. Retrieval matters. Adaptive retrieval decides per segment.";
  let at = view.state.doc.line(24).to;
  const gaps = await measureFrames(async () => {
    view.focus();
    for (const ch of text) {
      const before = view.state.doc.length;
      document.execCommand("insertText", false, ch);
      if (view.state.doc.length === before) {
        view.dispatch({ changes: { from: at, insert: ch }, selection: { anchor: at + 1 }, userEvent: "input.type" });
        at += 1;
      }
      await sleep(120);
      if (ch === ".") await sleep(300);
    }
  });
  return { gaps, chars: text.length };
}

export function registerPreviewScreens() {
  registerOverlay("preview-gallery", GalleryHost);
  registerOverlay("preview-window-screen", WindowScreenHost);

  registerScreen("03C", {
    description:
      "Preview window (03C): the window UI rendered in the main webview (720×900 at the top-left; --snapshot can't capture the second window)",
    route: manuscriptRoute,
    setup: async (ctx) => {
      const api = await openChapter(ctx);
      if (!api) return;
      setWindowScreen(api.projectId);
      // The window's pane follows the editor cursor (sync bar); then the page is aligned like the design.
      await sleep(600);
      const { windowPage } = await import("./window");
      previewNav.revealPage(windowPage());
      await sleep(600);
    },
  });

  registerScreen("03G", {
    description: "Manuscript: a sentence selected on chapter 3's first page in the preview + the one-time hint pill (03G)",
    route: manuscriptRoute,
    setup: async (ctx) => {
      const api = await openChapter(ctx);
      if (!api) return;
      const { previewDevHint, previewDevSelect } = await import("./PreviewPane");
      // The pane follows the cursor to the chapter's first page; select once its text layer is there.
      const ok = await until(() => previewDevSelect(api.projectId, SELECTED_SENTENCE), 10000);
      if (!ok) console.warn("[03G] sentence not found in the preview's text layer");
      previewDevHint(api.projectId);
      // WKWebView snapshots leave out native selection highlights: mirror the selection with boxes.
      if (ok) mirrorSelection();
      await sleep(200);
    },
  });

  registerScreen("preview-gallery", {
    description: "Preview pane (03A) + Document Settings spread (04A) with demo pages",
    setup: () => {
      setGallery("fresh");
    },
  });
  registerScreen("preview-perf", {
    description: "Measure keystroke → preview latency on the demo thesis (logs [perf] p50/p95)",
    route: manuscriptRoute,
    setup: async (ctx) => {
      const api = await openChapter(ctx);
      const pid = api?.projectId;
      if (!api || !pid) return;
      await sleep(1500);
      const { gaps, chars } = await typeSentences(api);
      await sleep(2000);
      const st = perfProbe.stats();
      const frames = frameStats(gaps);
      const pages = writeSession(pid).compile()?.pages.length ?? 0;
      console.warn(`[perf] keystroke→preview n=${st.n} p50=${st.p50.toFixed(1)}ms p95=${st.p95.toFixed(1)}ms (${chars} keys, ${pages} pages)`);
      console.warn(`[perf] frames n=${frames.n} p50=${frames.p50.toFixed(1)} p95=${frames.p95.toFixed(1)} max=${frames.max.toFixed(1)}ms`);
      console.warn(`[perf] samples ${perfProbe.samples().map((x) => Math.round(x)).join(" ")}`);
      console.warn(`[perf] gaps ${gaps.map((x) => Math.round(x)).join(" ")}`);
    },
  });
  registerScreen("preview-gallery-stale", {
    description: "Stale preview (03E) + the preview window variant with zoom (03C) with demo pages",
    setup: () => {
      setGallery("stale");
    },
  });
}

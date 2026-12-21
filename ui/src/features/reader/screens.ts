/**
 * Deep links for the reader artboards:
 *   02A  RAG paper (@abernathy2020selecting) in the reader at page 4, opened together with 2 more papers ("1 of 3")
 *   02B  its Highlights view
 *   02C  the same at 200 %, scrolled sideways under the cards, open-papers popup shown
 *   03H  Manuscript chapter 3 with the Paper pane (cursor after @abernathy2020selecting on line 24)
 *   03K  the same with the paper picker open
 */
import { registerScreen, type ScreenContext } from "~/shell/screens";
import { highlightsScreenState } from "./HighlightsView";
import { openPapers, setReaderTarget, whenMounted } from "./api";

export const DEMO_PAPER = "abernathy2020selecting";
/** 02A/02C: three papers opened together from the Library. */
const OPEN_TOGETHER = [DEMO_PAPER, "corrigan2024segmentlevel", "ballard2020twotower"];
/** 02D: a paper whose PDF file is not on this Mac. */
const MISSING_PAPER = "marlow2021study";
/** 02E: a paper replaced by another PDF version. */
const DIFFERENT_VERSION_PAPER = "everhart2023lookahead";
const CHAPTER = "chapters/03-retrieval.typ";
const pid = (ctx: ScreenContext) => ctx.mainProject?.id ?? "demo";
const sleep = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));

registerScreen("02A", {
  description: "Reader: paper + margin notes (page 4)",
  route: (ctx) => ({ kind: "reader", projectId: pid(ctx), citekey: DEMO_PAPER, mode: "paper" }),
  setup: async (ctx) => {
    setReaderTarget(pid(ctx), DEMO_PAPER, { page: 3 });
    openPapers(pid(ctx), OPEN_TOGETHER);
    await whenMounted("reader");
    const { activeReader } = await import("./api");
    await waitFor(() => !!(activeReader?.state.geometry()), 8000);
    if (!activeReader) return;
    // 02A: 110 %, page 4 flush under the toolbar, a text selection showing the glass pill.
    activeReader.state.setZoom(1.1);
    await sleep(300);
    const page4 = document.querySelector<HTMLElement>('[data-page="3"]');
    const scroller = page4?.parentElement?.parentElement;
    if (page4 && scroller) scroller.scrollTop = page4.offsetTop;
    await sleep(450);
    await selectWords(3, "We", 7);
  },
});

registerScreen("02C", {
  description: "Reader zoomed in to 200 %: page scrolled sideways under the floating cards, open-papers popup",
  route: (ctx) => ({ kind: "reader", projectId: pid(ctx), citekey: DEMO_PAPER, mode: "paper" }),
  setup: async (ctx) => {
    setReaderTarget(pid(ctx), DEMO_PAPER, { page: 3 });
    openPapers(pid(ctx), OPEN_TOGETHER);
    await whenMounted("reader");
    const { activeReader } = await import("./api");
    // The PDF column appears once the document loaded; its mount applies the fit zoom, so
    // zoom only after it published its geometry (otherwise the fit wins and 02C is not 200 %).
    await waitFor(() => !!(activeReader?.state.geometry()), 8000);
    if (!activeReader) return;
    activeReader.state.setZoom(2);
    await sleep(120);
    activeReader.state.goTo(3, 120);
    // Like the artboard: the page's left part is under the paper note (scrolled 246 px to the right).
    const scroller = document.querySelector<HTMLElement>("[data-reader-body] [data-page]")?.parentElement?.parentElement;
    if (scroller) scroller.scrollLeft = 246;
    await sleep(400);
    document.querySelector<HTMLButtonElement>('button[title="Open papers"]')?.click();
  },
});

/** Poll until `ready()` is true or `ms` passed. */
async function waitFor(ready: () => boolean, ms: number): Promise<void> {
  const start = performance.now();
  while (!ready() && performance.now() - start < ms) await sleep(16);
}

/** Select `count` words of the text layer of `page` starting at the word `first` (and simulate the mouse-up). */
async function selectWords(page: number, first: string, count: number): Promise<boolean> {
  const start = performance.now();
  let spans: HTMLElement[] = [];
  while (performance.now() - start < 8000) {
    spans = [...document.querySelectorAll<HTMLElement>(`[data-page="${page}"] [data-text-layer] > span`)];
    if (spans.length) break;
    await sleep(32);
  }
  const i = spans.findIndex((s) => s.textContent?.trim() === first);
  if (i < 0) return false;
  const a = spans[i]!.firstChild!;
  const b = spans[Math.min(spans.length - 1, i + count - 1)]!.firstChild!;
  const range = document.createRange();
  range.setStart(a, 0);
  range.setEnd(b, (b.textContent ?? "").trimEnd().length);
  const sel = window.getSelection()!;
  sel.removeAllRanges();
  sel.addRange(range);
  const r0 = spans[i]!.getBoundingClientRect();
  const r1 = range.getBoundingClientRect();
  const scroller = spans[i]!.closest("[data-page]")!.parentElement!.parentElement!;
  scroller.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true, clientX: r0.left + 1, clientY: r0.top + 2, button: 0 }));
  scroller.dispatchEvent(new PointerEvent("pointerup", { bubbles: true, clientX: r1.right - 1, clientY: r1.bottom - 2, button: 0 }));
  return true;
}

registerScreen("02A-flow", {
  description: "Reader: section-note composer (Comment tool) + selection pill over a fresh selection, like the 02A artboard",
  route: (ctx) => ({ kind: "reader", projectId: pid(ctx), citekey: DEMO_PAPER, mode: "paper" }),
  setup: async (ctx) => {
    setReaderTarget(pid(ctx), DEMO_PAPER, { page: 3 });
    await whenMounted("reader");
    const { activeReader } = await import("./api");
    if (!activeReader) return;
    activeReader.state.setTool("comment");
    await selectWords(3, "Concretely,", 12);
    await sleep(50);
    activeReader.state.setTool("highlight");
    (document.activeElement as HTMLElement | null)?.blur();
    await selectWords(3, "We", 9);
  },
});

registerScreen("02A-perf", {
  description: "Reader perf: jump through pages and log page-visible timings (low-res / sharp tiles) to the dev log",
  route: (ctx) => ({ kind: "reader", projectId: pid(ctx), citekey: DEMO_PAPER, mode: "paper" }),
  setup: async (ctx) => {
    setReaderTarget(pid(ctx), DEMO_PAPER, { page: 0 });
    await whenMounted("reader");
    const { activeReader } = await import("./api");
    const { readerPerfSamples } = await import("./perf");
    if (!activeReader) return;
    await sleep(800);
    // Cold pass (pages never rendered at this scale), then a warm pass over the same pages.
    for (const pass of ["cold", "warm"] as const) {
      const before = readerPerfSamples().length;
      for (const p of [6, 12, 2, 16, 9]) {
        activeReader.state.goTo(p);
        await sleep(400);
        activeReader.state.goTo(0);
        await sleep(250);
      }
      const s = readerPerfSamples().slice(before);
      const tiles = s.filter((x) => x.kind === "tiles" && x.page !== 0).map((x) => x.ms);
      const low = s.filter((x) => x.kind === "low" && x.page !== 0).map((x) => x.ms);
      const fmt = (v: number[]) => (v.length ? `n=${v.length} median=${[...v].sort((a, b) => a - b)[v.length >> 1]} max=${Math.max(...v)}` : "n=0");
      console.warn(`[reader-perf] ${pass}: tiles ${fmt(tiles)} ms · low ${fmt(low)} ms`);
    }
  },
});

registerScreen("02D", {
  description: "Reader: PDF not on this Mac (placeholder, side panels still there)",
  route: (ctx) => ({ kind: "reader", projectId: pid(ctx), citekey: MISSING_PAPER, mode: "paper" }),
  setup: async (ctx) => {
    setReaderTarget(pid(ctx), MISSING_PAPER, { page: 3 });
    openPapers(pid(ctx), [MISSING_PAPER, ...OPEN_TOGETHER]);
    await whenMounted("reader");
  },
});

registerScreen("02E", {
  description: "Reader: different PDF version, highlights placed by text, one not found",
  route: (ctx) => ({ kind: "reader", projectId: pid(ctx), citekey: DIFFERENT_VERSION_PAPER, mode: "paper" }),
  setup: async (ctx) => {
    setReaderTarget(pid(ctx), DIFFERENT_VERSION_PAPER, { page: 3 });
    openPapers(pid(ctx), [DIFFERENT_VERSION_PAPER, ...OPEN_TOGETHER]);
    await whenMounted("reader");
  },
});

registerScreen("02B", {
  description: "Reader: Highlights view",
  route: (ctx) => ({ kind: "reader", projectId: pid(ctx), citekey: DEMO_PAPER, mode: "highlights" }),
  setup: () => whenMounted("reader"),
});

registerScreen("03H", {
  description: "Manuscript: Paper pane for the paper cited at the cursor",
  route: (ctx) => ({ kind: "project", projectId: pid(ctx), view: "manuscript" }),
  setup: (ctx) => paneAtLine24(ctx),
});

registerScreen("03K", {
  description: "Manuscript: Paper pane with the paper picker open (Follow cursor · cited in this chapter · recently opened)",
  route: (ctx) => ({ kind: "project", projectId: pid(ctx), view: "manuscript" }),
  setup: async (ctx) => {
    await paneAtLine24(ctx);
    const start = performance.now();
    const button = () => document.querySelector<HTMLButtonElement>('button[title="Choose the paper"]');
    // The picker lists the chapter's papers once the cursor scan ran (300 ms debounce).
    while (!button() && performance.now() - start < 8000) await sleep(50);
    await sleep(700);
    button()?.click();
  },
});

/** Chapter 3 with the Paper pane, cursor after `@abernathy2020selecting` on line 24. */
async function paneAtLine24(ctx: ScreenContext) {
  {
    const { whenManuscript } = await import("~/features/write/manuscriptApi");
    const api = await whenManuscript(pid(ctx));
    if (!api) return;
    api.setPane("paper");
    api.open(CHAPTER);
    const start = performance.now();
    while (!(api.fileLoaded(CHAPTER) && api.view()) && performance.now() - start < 8000) await sleep(16);
    const doc = api.view()?.state.doc;
    if (!doc || doc.lines < 24) return;
    const line = doc.line(24);
    const i = line.text.indexOf(`@${DEMO_PAPER}`);
    api.reveal({ path: CHAPTER, offset: i >= 0 ? line.from + i + DEMO_PAPER.length + 1 : line.to, center: false });
  }
}

// ── 07S states ─────────────────────────────────────────────────────────────

/** 07S: Highlights view of a paper with no highlights. */
registerScreen("07S-highlights-empty", {
  description: "States: Highlights — no highlights yet",
  route: (ctx) => ({ kind: "reader", projectId: pid(ctx), citekey: "elmsley2024grounded", mode: "highlights" }),
  setup: () => whenMounted("reader"),
});

/** 07S: Highlights view where the active filter matches nothing. */
registerScreen("07S-highlights-filter", {
  description: "States: Highlights — no highlights match this filter",
  route: (ctx) => {
    highlightsScreenState.withNotes = true;
    return { kind: "reader", projectId: pid(ctx), citekey: "underhill2021routing", mode: "highlights" };
  },
  setup: () => whenMounted("reader"),
});

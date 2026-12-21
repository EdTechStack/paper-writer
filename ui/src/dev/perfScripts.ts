/**
 * Performance scripts (`--perf-script <name>`, Issue 5 §3.1). Each script is a
 * deterministic deep link (`perf-<name>`) that drives the real app, measures,
 * writes `.context/perf/<name>.json` and quits.
 *
 *   perf-motion   §2 interaction list → frames, dropped , max frame, jumps
 *   perf-scroll   10k-row virtual list scroll → fps, dropped frames
 *   perf-palette  ⌘K open + typing → keystroke → results
 *   perf-typing   editor typing → keystroke → paint, frame gaps
 *   perf-preview  typing with the live preview → key → page swap, compile ms
 *   perf-pinch    trackpad pinch (gesture + ctrl-wheel) → frames, step paint, page requests
 *   perf-soak     open/close papers, type, switch projects → memory growth
 *
 * `--perf-short` (CI) shortens the soak/typing durations. Reports include the
 * IPC breakdown and backend event counts of the run.
 */

import { registerScreen, type ScreenContext } from "~/shell/screens";
import { call, commands, type ProjectSummary } from "~/ipc/client";
import { ipcBreakdown, ipcMark, ipcSince, summarize, type Summary } from "./ipcStats";
import { DROPPED_MS, JUMP_MS, LONG_TASK_MS, frameSummary, motionBudget, startLongTasks } from "./frameStats";
import { router, type ProjectView } from "~/shell/router";
import { palette } from "~/shell/slots";
import { setInstantMotion } from "~/design/motion";
import { openNewProject } from "~/features/projects/newProjectRequest";
import { projects } from "~/shell/stores";

/** Set while a perf script runs: the idle chunk preload must not interfere. */
export const perfScriptActive = { value: false };

const sleep = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));

function waitFor<T>(fn: () => T | null | undefined, timeoutMs: number): Promise<T | null> {
  const start = performance.now();
  return new Promise((resolve) => {
    const tick = () => {
      const v = fn();
      if (v) resolve(v);
      else if (performance.now() - start > timeoutMs) resolve(null);
      else setTimeout(tick, 16);
    };
    tick();
  });
}

const round = (v: number) => Math.round(v * 10) / 10;

// ── Frames ───────────────────────────────────────────────────────────────────

type FrameMonitor = { stop: () => number[] };

function startFrames(): FrameMonitor {
  const gaps: number[] = [];
  let running = true;
  let last = performance.now();
  const tick = (t: number) => {
    if (!running) return;
    gaps.push(t - last);
    last = t;
    requestAnimationFrame(tick);
  };
  requestAnimationFrame(tick);
  return {
    stop: () => {
      running = false;
      return gaps;
    },
  };
}

type Interaction = { name: string; run: () => void | Promise<void>; settleMs?: number };

async function runInteraction(name: string, run: () => void | Promise<void>, settleMs = 600) {
  const monitor = startFrames();
  const started = performance.now();
  let error: unknown = null;
  try {
    await run();
    await sleep(settleMs);
  } catch (e) {
    error = e;
  }
  const frames = monitor.stop();
  if (error) throw error;
  return { name, duration_ms: round(performance.now() - started), ...frameSummary(frames) };
}

// ── Reporting ────────────────────────────────────────────────────────────────

async function finish(name: string, report: Record<string, unknown>, mark: number) {
  const stats = await call(commands.devProbeStats());
  if (stats.ok) {
    try {
      report.backend_events = JSON.parse(stats.data);
    } catch {
      report.backend_events = stats.data;
    }
  }
  report.ipc = ipcBreakdown(ipcSince(mark)).slice(0, 20);
  report.ipc_summary = summarize(ipcSince(mark).map((r) => r.ms));
  report.finished_at = new Date().toISOString();
  await call(commands.devPerfReport(name, JSON.stringify(report, null, 2)));
}

function fail(name: string, error: unknown) {
  void call(commands.devE2eResult(false, `perf ${name}: ${String(error)}`));
}

const pid = (ctx: ScreenContext) => ctx.mainProject?.id ?? "demo";

/** The shell mounts the overlay hosts only after its boot finishes; the setup must return first. */
function schedule(run: () => Promise<void>) {
  setTimeout(() => void run(), 0);
}

/** Wait for the route view to exist after boot (manuscript editor, library table). */
async function waitForShell() {
  await waitFor(() => projects.loaded, 15_000);
  await sleep(500);
  await waitFor(() => document.querySelector<HTMLElement>(".cm-content, table, [class*='list']"), 15_000);
  await sleep(400);
}

function projectRoute(projectId: string, view: ProjectView = "manuscript") {
  return { kind: "project" as const, projectId, view };
}

// ── Motion ───────────────────────────────────────────────────────────────────

/** Escape on whatever has focus, so the palette's own handler and the document-level sheet handler both see it. */
function pressEscape() {
  const el = document.activeElement ?? document.body;
  el.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }));
}

/** The 05b motion budgets: max dropped frames per catalogue row. */
type MotionRow = {
  code: string;
  name: string;
  dropped: number;
  /** Outside the measurement: open the view so the row only measures its motion. */
  prepare: () => Promise<void>;
  run: () => void | Promise<void>;
  cleanup?: () => void;
  settleMs?: number;
};

const firstLibraryRow = () => document.querySelector<HTMLElement>("[data-row-key]");

async function openAllPapers() {
  router.navigate({ kind: "home", filter: "all-papers" });
  const row = await waitFor(firstLibraryRow, 15_000);
  if (!row) throw new Error("All Papers rows never appeared");
  await sleep(500);
}

/** Visit Notes first so the area-switch row measures the motion, not a cold data load. */
async function prepareAreaSwitch(projectId: string) {
  router.navigate(projectRoute(projectId, "notes"));
  await waitFor(() => document.querySelector('[data-note], [role="listbox"]'), 15_000);
  await sleep(400);
  await openAllPapers();
}

async function openLibrary(projectId: string) {
  router.navigate(projectRoute(projectId, "library"));
  const row = await waitFor(firstLibraryRow, 15_000);
  if (!row) throw new Error("Library rows never appeared");
  await sleep(500);
}

async function openManuscript(projectId: string) {
  router.navigate(projectRoute(projectId, "manuscript"));
  const editor = await waitFor(() => document.querySelector<HTMLElement>(".cm-content"), 15_000);
  if (!editor) throw new Error("editor never appeared");
  await sleep(700);
}

function columnButton(label: string): HTMLButtonElement | null {
  const buttons = [...document.querySelectorAll<HTMLButtonElement>('[role="columnheader"] button')];
  return buttons.find((b) => b.textContent?.trim().startsWith(label)) ?? null;
}

function paneButton(label: string): HTMLButtonElement | null {
  const group = document.querySelector<HTMLElement>('[role="group"][aria-label="Right pane"]');
  return group?.querySelector<HTMLButtonElement>(`button[aria-label="${label}"]`) ?? null;
}

type NarrowController = { set: (narrow: boolean) => void; restore: () => void };

/**
 * C2 hides the inspector when the window is narrower than 1280 px. The snapshot
 * window is 1520 px wide, so simulate the width change on the real
 * `matchMedia` query that `useNarrowWindow` subscribes to. Other queries go to
 * the native implementation; the stub is removed after the row.
 */
function simulateNarrowWindow(): NarrowController {
  const original = window.matchMedia.bind(window);
  const listeners = new Set<(e: { matches: boolean }) => void>();
  const query = {
    media: "(max-width: 1279px)",
    matches: false,
    onchange: null,
    addEventListener: (_type: string, fn: (e: { matches: boolean }) => void) => listeners.add(fn),
    removeEventListener: (_type: string, fn: (e: { matches: boolean }) => void) => listeners.delete(fn),
    addListener: (fn: (e: { matches: boolean }) => void) => listeners.add(fn),
    removeListener: (fn: (e: { matches: boolean }) => void) => listeners.delete(fn),
    dispatchEvent: () => false,
  };
  window.matchMedia = ((media: string) =>
    media.includes("max-width: 1279px") ? (query as unknown as MediaQueryList) : original(media)) as typeof window.matchMedia;
  return {
    set: (narrow) => {
      query.matches = narrow;
      for (const fn of listeners) fn({ matches: narrow });
    },
    restore: () => {
      window.matchMedia = original;
      listeners.clear();
    },
  };
}

function motionRows(projectId: string): MotionRow[] {
  let narrowWindow: NarrowController | null = null;
  return [
    {
      code: "A1",
      name: "area switch: All Papers 312 rows → Notes",
      dropped: 0,
      prepare: () => prepareAreaSwitch(projectId),
      run: () => router.navigate(projectRoute(projectId, "notes")),
      settleMs: 800,
    },
    {
      code: "A3",
      name: "drill in: open a paper from the Library",
      dropped: 2,
      prepare: async () => {
        await openLibrary(projectId);
        // Warm the reader once so the row measures the zoom, not the first PDF load.
        firstLibraryRow()?.dispatchEvent(new MouseEvent("dblclick", { bubbles: true, cancelable: true }));
        await waitFor(() => document.querySelector('[data-reader-body], [aria-label="Paper pages"]'), 15_000);
        await sleep(500);
        await openLibrary(projectId);
      },
      run: () => {
        const row = firstLibraryRow();
        if (!row) throw new Error("no library row to open");
        row.dispatchEvent(new MouseEvent("dblclick", { bubbles: true, cancelable: true }));
      },
      settleMs: 900,
    },
    {
      code: "B1",
      name: "re-sort the 312-row All Papers list",
      dropped: 2,
      prepare: openAllPapers,
      run: () => {
        const current = [...document.querySelectorAll<HTMLElement>('[role="columnheader"]')].find(
          (c) => c.getAttribute("aria-sort") && c.getAttribute("aria-sort") !== "none",
        );
        const label = current?.textContent?.trim().startsWith("Year") ? "Title" : "Year";
        const button = columnButton(label);
        if (!button) throw new Error(`no ${label} sort header`);
        button.click();
      },
      settleMs: 800,
    },
    {
      code: "C3",
      name: "pane switch: Preview → Notes",
      dropped: 2,
      prepare: async () => {
        await openManuscript(projectId);
        // Warm the Notes pane, then return to Preview: the row measures a cached switch.
        paneButton("Notes")?.click();
        await sleep(600);
        paneButton("Preview")?.click();
        await sleep(600);
      },
      run: () => {
        const button = paneButton("Notes");
        if (!button) throw new Error("no Notes pane toggle");
        button.click();
      },
      settleMs: 800,
    },
    {
      code: "C2",
      name: "inspector toggle: window narrower than 1280 px",
      dropped: 2,
      prepare: async () => {
        // Stub before the Library mounts so its useNarrowWindow query is ours.
        narrowWindow = simulateNarrowWindow();
        await openLibrary(projectId);
        await waitFor(() => document.querySelector('aside[aria-label="Paper details"]'), 5_000);
        await sleep(300);
      },
      run: () => {
        if (!narrowWindow) throw new Error("narrow-window stub missing");
        narrowWindow.set(true);
      },
      cleanup: () => {
        narrowWindow?.restore();
        narrowWindow = null;
      },
      settleMs: 800,
    },
  ];
}

type MotionRowResult = ReturnType<typeof frameSummary> & {
  code: string;
  name: string;
  duration_ms: number;
  budget_dropped: number;
  long_task_budget_ms: number;
  long_task_supported: boolean;
  long_tasks: number;
  max_long_task_ms: number;
  pass: boolean;
  dropped_ok: boolean;
  long_task_ok: boolean;
  error?: string;
};

async function runMotionRow(row: MotionRow): Promise<MotionRowResult> {
  const base = {
    code: row.code,
    name: row.name,
    budget_dropped: row.dropped,
    long_task_budget_ms: LONG_TASK_MS,
  };
  try {
    await row.prepare();
    const frames = startFrames();
    const tasks = startLongTasks();
    const started = performance.now();
    await row.run();
    await sleep(row.settleMs ?? 700);
    const summary = frameSummary(frames.stop());
    const long = tasks.stop();
    const budget = motionBudget(summary.dropped, long, row.dropped);
    return {
      ...base,
      ...summary,
      duration_ms: round(performance.now() - started),
      long_task_supported: long.supported,
      long_tasks: long.count,
      max_long_task_ms: round(long.max_ms),
      ...budget,
    };
  } catch (e) {
    return {
      ...base,
      ...frameSummary([]),
      duration_ms: 0,
      long_task_supported: false,
      long_tasks: 0,
      max_long_task_ms: 0,
      pass: false,
      dropped_ok: false,
      long_task_ok: false,
      error: String(e),
    };
  } finally {
    row.cleanup?.();
  }
}

async function motion(ctx: ScreenContext) {
  const projectId = pid(ctx);
  const mark = ipcMark();
  const interactions: Awaited<ReturnType<typeof runInteraction>>[] = [];
  const setNativeValue = (input: HTMLInputElement, value: string) => {
    const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set;
    setter?.call(input, value);
    input.dispatchEvent(new Event("input", { bubbles: true }));
  };

  // `--screen` mode turns springs off for deterministic snapshots; the motion
  // probe measures the real animations.
  setInstantMotion(false);
  await waitForShell();
  await sleep(800);

  // Issue 5b catalogue rows, each measured against its own budget.
  const rows: MotionRowResult[] = [];
  for (const row of motionRows(projectId)) rows.push(await runMotionRow(row));
  router.reset(projectRoute(projectId, "manuscript"));
  await waitForShell();

  const steps: Interaction[] = [
    { name: "sidebar.library", run: () => router.navigate(projectRoute(projectId, "library")), settleMs: 700 },
    { name: "sidebar.manuscript", run: () => router.navigate(projectRoute(projectId, "manuscript")) },
    { name: "sidebar.history", run: () => router.navigate(projectRoute(projectId, "history")) },
    { name: "sidebar.export", run: () => router.navigate(projectRoute(projectId, "export")) },
    { name: "segment.all", run: () => router.navigate(projectRoute(projectId, "library")) },
    {
      name: "palette.open",
      run: () => palette.open(),
      settleMs: 700,
    },
    {
      name: "palette.type",
      run: async () => {
        const input = await waitFor(() => document.querySelector<HTMLInputElement>("input"), 2000);
        if (!input) return;
        input.focus();
        for (const ch of "granularity") {
          setNativeValue(input, input.value + ch);
          await sleep(40);
        }
      },
      settleMs: 900,
    },
    {
      name: "palette.close",
      run: () => pressEscape(),
    },
    {
      name: "sheet.open",
      run: () => openNewProject(),
      settleMs: 800,
    },
    {
      name: "sheet.close",
      run: () => pressEscape(),
    },
  ];
  for (const step of steps) interactions.push(await runInteraction(step.name, step.run, step.settleMs));

  const failedRows = rows.filter((r) => !r.pass);
  const summary = {
    frames: interactions.reduce((a, i) => a + i.frames, 0),
    dropped: interactions.reduce((a, i) => a + i.dropped, 0),
    jumps: interactions.reduce((a, i) => a + i.jumps, 0),
    dropped_definition: `frame gap ≥ ${DROPPED_MS} ms`,
    jump_definition: `frame gap ≥ ${JUMP_MS} ms`,
    worst: [...interactions].sort((a, b) => b.dropped - a.dropped || b.max_frame_ms - a.max_frame_ms)[0]?.name ?? null,
    rows: rows.length,
    rows_passed: rows.length - failedRows.length,
    rows_failed: failedRows.map((r) => r.code),
    rows_pass: failedRows.length === 0,
    long_task_definition: `main-thread task > ${LONG_TASK_MS} ms (frame gaps judge WebKit)`,
  };
  await finish(
    "motion",
    { script: "motion", project_id: projectId, rows, interactions, summary },
    mark,
  );
}

// ── Scroll (10k rows) ────────────────────────────────────────────────────────

async function scroll() {
  const mark = ipcMark();
  const { mountLargeList } = await import("./PerfListView");
  const list = mountLargeList(10_000);
  await sleep(600);
  const monitor = startFrames();
  const frames: number[] = [];
  // 30 s of continuous scrolling, one viewport per 200 ms (fast wheel / trackpad flick).
  let scrolls = 0;
  const started = performance.now();
  while (performance.now() - started < 8_000) {
    list.scrollBy(list.rowHeight * 3);
    scrolls++;
    await sleep(60);
  }
  frames.push(...monitor.stop());
  const rows = list.renderedRows();
  list.dispose();
  await finish(
    "scroll",
    {
      script: "scroll",
      rows: 10_000,
      rendered_rows_max: rows,
      scroll_steps: scrolls,
      ...frameSummary(frames),
      budget: "120 fps; dropped frames = 0 at 60 Hz",
    },
    mark,
  );
}

// ── ⌘K typing ────────────────────────────────────────────────────────────────

const setNativeValue = (input: HTMLInputElement, value: string) => {
  const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set;
  setter?.call(input, value);
  input.dispatchEvent(new Event("input", { bubbles: true }));
};

async function paletteTyping(ctx: ScreenContext) {
  const mark = ipcMark();
  const projectId = ctx.mainProject?.id ?? "demo";
  router.reset(projectRoute(projectId, "manuscript"));
  await waitForShell();
  palette.open();
  const input = await waitFor(
    () => document.querySelector<HTMLInputElement>('.overlay input, [role="dialog"] input, input'),
    3000,
  );
  if (!input) throw new Error("palette input never appeared");
  input.focus();
  const latencies: number[] = [];
  const monitor = startFrames();
  const query = "granularity";
  for (let i = 0; i < query.length; i++) {
    const started = performance.now();
    setNativeValue(input, query.slice(0, i + 1));
    // Results land on the next paint that follows the backend reply.
    await new Promise<void>((resolve) => {
      let done = false;
      const finishOnce = () => {
        if (done) return;
        done = true;
        requestAnimationFrame(() => resolve());
      };
      const observer = new MutationObserver(() => {
        observer.disconnect();
        finishOnce();
      });
      observer.observe(document.body, { childList: true, subtree: true, characterData: true });
      setTimeout(() => {
        observer.disconnect();
        finishOnce();
      }, 250);
    });
    latencies.push(performance.now() - started);
    await sleep(120);
  }
  const frames = monitor.stop();
  await finish(
    "palette",
    {
      script: "palette",
      query,
      keystroke_to_results: summarize(latencies),
      per_key_ms: latencies.map(round),
      ...frameSummary(frames),
      budget: "≤ 16 ms per keystroke for 10k items (backend bench: crates/search)",
    },
    mark,
  );
}

// ── Typing / preview ─────────────────────────────────────────────────────────

const CHAPTER = "chapters/03-retrieval.typ";
const SENTENCE = " Adaptive retrieval decides per segment. We follow Abernathy for evidence.";

async function openChapter(ctx: ScreenContext): Promise<{ projectId: string; el: HTMLElement } | null> {
  const projectId = ctx.mainProject?.id;
  if (!projectId) return null;
  const { whenManuscript } = await import("~/features/write/manuscriptApi");
  const api = await whenManuscript(projectId);
  if (!api) return null;
  api.setPane("preview");
  api.open(CHAPTER);
  const el = await waitFor(() => document.querySelector<HTMLElement>(".cm-content"), 10_000);
  return el ? { projectId, el } : null;
}

/** Type one character through the DOM input path and wait for the next painted frame. */
function typeChar(el: HTMLElement, ch: string) {
  el.focus();
  const before = el.textContent?.length ?? 0;
  document.execCommand("insertText", false, ch);
  if ((el.textContent?.length ?? 0) === before) {
    el.dispatchEvent(new InputEvent("beforeinput", { inputType: "insertText", data: ch, bubbles: true, cancelable: true }));
  }
}

async function typeRun(el: HTMLElement, text: string, cps: number, onKey: (ms: number) => void) {
  for (const ch of text) {
    const started = performance.now();
    typeChar(el, ch);
    await new Promise<void>((r) => requestAnimationFrame(() => r()));
    onKey(performance.now() - started);
    await sleep(1000 / cps);
  }
}

async function typingScript(ctx: ScreenContext) {
  const mark = ipcMark();
  const target = await openChapter(ctx);
  if (!target) throw new Error("editor never appeared");
  await sleep(1200);
  const monitor = startFrames();
  const paints: number[] = [];
  const count = 120;
  const text = SENTENCE.repeat(Math.ceil(count / SENTENCE.length)).slice(0, count);
  await typeRun(target.el, text, 12, (ms) => paints.push(ms));
  const frames = monitor.stop();
  await finish(
    "typing",
    {
      script: "typing",
      project_id: target.projectId,
      keys: count,
      keystroke_to_paint: summarize(paints),
      ...frameSummary(frames),
      budget: "≤ 8 ms keystroke → editor paint",
    },
    mark,
  );
}

async function previewScript(ctx: ScreenContext) {
  const mark = ipcMark();
  const target = await openChapter(ctx);
  if (!target) throw new Error("editor never appeared");
  const { perfProbe } = await import("~/features/write/seams");
  const { writeSession } = await import("~/features/write/session");
  perfProbe.reset();
  // Warm start: the first compile and its page images are on screen.
  await sleep(1500);
  const monitor = startFrames();
  const paints: number[] = [];
  const text = SENTENCE.repeat(3);
  await typeRun(target.el, text, 8, (ms) => paints.push(ms));
  await sleep(2500);
  const frames = monitor.stop();
  const keys = perfProbe.stats();
  const compile = writeSession(target.projectId).compile();
  await finish(
    "preview",
    {
      script: "preview",
      project_id: target.projectId,
      keys: text.length,
      keystroke_to_paint: summarize(paints),
      keystroke_to_preview: { n: keys.n, p50_ms: round(keys.p50), p95_ms: round(keys.p95) },
      compile_ms: compile?.duration_ms ?? null,
      pages: compile?.pages.length ?? null,
      ...frameSummary(frames),
      budget: "keystroke → preview p50 ≤ 60 ms, p95 ≤ 150 ms",
    },
    mark,
  );
}

// ── Pinch ────────────────────────────────────────────────────────────────────

/**
 * Trackpad pinch as WebKit delivers it on macOS: `gesturestart` /
 * `gesturechange` (`scale`) / `gestureend`, and `wheel` with `ctrlKey` and a
 * small `deltaY`. A fake pinch is one step: dispatch, then wait for the next
 * painted frame and read how far the page actually zoomed.
 */
type PinchKind = "gesture" | "wheel" | "mixed" | "oneway" | "control";

type PinchRun = {
  kind: PinchKind;
  steps: number;
  frame: ReturnType<typeof frameSummary>;
  settle: ReturnType<typeof frameSummary>;
  step_paint: Summary;
  long_tasks: number;
  max_long_task_ms: number;
  page_requests: number;
  page_requests_per_step: number;
  settle_page_requests: number;
  ipc_calls: number;
  ipc_per_step: number;
  ipc_top: { name: string; count: number }[];
  stuck_steps: number;
  /** Steps whose page layout width changed (a re-layout, not just a transform). */
  layout_steps: number;
  zoom_start: number;
  zoom_end: number;
};

function fireGesture(el: HTMLElement, type: string, scale: number, x: number, y: number) {
  const e = new Event(type, { bubbles: true, cancelable: true });
  Object.assign(e, { scale, clientX: x, clientY: y });
  el.dispatchEvent(e);
}

function fireCtrlWheel(el: HTMLElement, deltaY: number, x: number, y: number) {
  el.dispatchEvent(new WheelEvent("wheel", { bubbles: true, cancelable: true, ctrlKey: true, deltaY, clientX: x, clientY: y }));
}

/** Count page images (`<img src=twpdf/…>` / `twpreview`) requested while `run` is active, on and off DOM. */
async function withPageRequestCount<T>(run: () => Promise<T>): Promise<{ value: T; requests: number }> {
  const proto = HTMLImageElement.prototype;
  const desc = Object.getOwnPropertyDescriptor(proto, "src");
  let requests = 0;
  if (desc?.set && desc.get) {
    Object.defineProperty(proto, "src", {
      configurable: true,
      get: desc.get,
      set(this: HTMLImageElement, v: string) {
        if (typeof v === "string" && /twpdf:\/\/|twpreview:\/\/|twpdf\.localhost|twpreview\.localhost/.test(v)) requests++;
        desc.set!.call(this, v);
      },
    });
  }
  try {
    return { value: await run(), requests };
  } finally {
    if (desc) Object.defineProperty(proto, "src", desc);
  }
}

function visibleByLabel(label: string): HTMLElement | null {
  const all = [...document.querySelectorAll<HTMLElement>(`[aria-label="${label}"]`)];
  return all.find((el) => el.getBoundingClientRect().width > 20) ?? null;
}

const pageWidth = (root: ParentNode) => root.querySelector<HTMLElement>("[data-page]")?.getBoundingClientRect().width ?? 0;
/** Layout width (ignores CSS transforms): changes when the pinch re-lays out the pages. */
const pageLayoutWidth = (root: ParentNode) => root.querySelector<HTMLElement>("[data-page]")?.offsetWidth ?? 0;

/** The next frame: one step per frame, like a 60–120 Hz WebKit pinch (not one per 33 ms). */
const nextPaint = () => new Promise<void>((r) => requestAnimationFrame(() => r()));

async function runPinch(
  scroller: HTMLElement,
  kind: PinchKind,
  o: { steps: number; wheelDelta: number; wheelStep: number },
): Promise<PinchRun> {
  const rect = scroller.getBoundingClientRect();
  const x = rect.left + rect.width / 2;
  const y = rect.top + rect.height / 2;
  const monitor = startFrames();
  const mark = ipcMark();
  const longTasks: number[] = [];
  let observer: PerformanceObserver | null = null;
  try {
    observer = new PerformanceObserver((list) => {
      for (const e of list.getEntries()) longTasks.push(e.duration);
    });
    observer.observe({ entryTypes: ["longtask"] });
  } catch {
    // WebKit does not expose the longtask entry type: frame gaps cover it.
  }
  const paint: number[] = [];
  let stuck = 0;
  let layoutSteps = 0;
  let layoutWidth = pageLayoutWidth(scroller);
  const startWidth = pageWidth(scroller);
  let cumulative = 0;
  /** Expected zoom factor from the events (inside 70–145 %; gesture and wheel must not compound). */
  let wheelCum = 1;
  const wheelFactor = Math.exp(o.wheelDelta * o.wheelStep);
  const gestureSides = kind === "gesture" || kind === "mixed" || kind === "oneway";
  const wheelSides = kind === "wheel" || kind === "mixed";
  if (gestureSides) fireGesture(scroller, "gesturestart", 1, x, y);

  const runSteps = async () => {
    for (let i = 1; i <= o.steps; i++) {
      const dir = kind === "oneway" ? 1 : i <= o.steps / 2 ? 1 : -1;
      const started = performance.now();
      if (gestureSides) {
        cumulative += dir * (kind === "oneway" ? 0.045 : 0.03);
        fireGesture(scroller, "gesturechange", 1 + cumulative, x, y);
      }
      if (wheelSides) fireCtrlWheel(scroller, -dir * o.wheelDelta, x, y);
      await nextPaint();
      paint.push(performance.now() - started);
      if (wheelSides) wheelCum = dir > 0 ? wheelCum * wheelFactor : wheelCum / wheelFactor;
      const expected = (gestureSides ? 1 + cumulative : 1) * (kind === "mixed" ? 1 : wheelSides ? wheelCum : 1);
      const nextLayout = pageLayoutWidth(scroller);
      if (nextLayout !== layoutWidth) {
        layoutWidth = nextLayout;
        layoutSteps++;
      }
      const shown = pageWidth(scroller) / startWidth;
      // Inside 70–145 % the zoom follows the fingers; a step that does not move there is stuck.
      // (On "mixed" the wheel events must be ignored while the gesture runs: the factor is the gesture's.)
      if (kind !== "control" && expected > 0.7 && expected < 1.45 && Math.abs(shown / expected - 1) > 0.08) stuck++;
    }
    if (gestureSides) fireGesture(scroller, "gestureend", 1, x, y);
  };

  const counted = await withPageRequestCount(runSteps);
  const frames = monitor.stop();
  // The sharp re-render after the release (tiles of the new scale decode; old ones stay on screen).
  const settleMonitor = startFrames();
  const settled = await withPageRequestCount(() => sleep(600));
  const settleFrames = settleMonitor.stop();
  observer?.disconnect();
  const ipc = ipcSince(mark);
  const names = new Map<string, number>();
  for (const r of ipc) names.set(r.name, (names.get(r.name) ?? 0) + 1);
  const top = [...names].sort((a, b) => b[1] - a[1]).slice(0, 4).map(([n, c]) => ({ name: n, count: c }));
  return {
    kind,
    steps: o.steps,
    frame: frameSummary(frames),
    settle: frameSummary(settleFrames),
    step_paint: summarize(paint),
    long_tasks: longTasks.length,
    max_long_task_ms: round(Math.max(0, ...longTasks)),
    page_requests: counted.requests,
    page_requests_per_step: round(counted.requests / o.steps),
    settle_page_requests: settled.requests,
    ipc_calls: ipc.length,
    ipc_per_step: round(ipc.length / o.steps),
    ipc_top: top,
    stuck_steps: stuck,
    layout_steps: layoutSteps,
    zoom_start: round(startWidth),
    zoom_end: round(pageWidth(scroller)),
  };
}

type Store = { el: HTMLElement; dispose: () => void };

/** The preview window's UI in the main webview (03C does the same; --snapshot can't capture a second window). */
async function mountPreviewWindowHost(projectId: string): Promise<Store> {
  const { render } = await import("solid-js/web");
  const { createComponent } = await import("solid-js");
  const { PreviewWindow } = await import("~/features/preview/window");
  const host = document.createElement("div");
  host.style.cssText = "position:fixed;inset:0;z-index:9999;display:flex;background:var(--c-canvas)";
  document.body.append(host);
  const dispose = render(() => createComponent(PreviewWindow, { projectId, persist: false }), host);
  return {
    el: host,
    dispose: () => {
      dispose();
      host.remove();
    },
  };
}

async function pinchScript(ctx: ScreenContext) {
  const mark = ipcMark();
  const projectId = pid(ctx);
  const phases: { place: string; runs: PinchRun[] }[] = [];

  const pinchPhase = async (place: string, root: ParentNode, wheelDelta: number, wheelStep: number) => {
    const scroller = root.querySelector<HTMLElement>('[aria-label="Pages"]') ?? visibleByLabel("Pages");
    if (!scroller) throw new Error(`${place}: no preview scroller`);
    await sleep(400);
    const runs = [
      await runPinch(scroller, "control", { steps: 36, wheelDelta, wheelStep }),
      await runPinch(scroller, "gesture", { steps: 36, wheelDelta, wheelStep }),
      await runPinch(scroller, "wheel", { steps: 36, wheelDelta, wheelStep }),
      await runPinch(scroller, "mixed", { steps: 36, wheelDelta, wheelStep }),
    ];
    phases.push({ place, runs });
  };

  // 1. 03A Manuscript live preview pane.
  const target = await openChapter(ctx);
  if (!target) throw new Error("editor never appeared");
  await sleep(1200);
  await pinchPhase("03A preview pane", document, 2, 0.01);

  // 2. The preview window (window variant at 100 %).
  const win = await mountPreviewWindowHost(target.projectId);
  await sleep(1200);
  await pinchPhase("preview window", win.el, 2, 0.01);
  win.dispose();

  // 3. 02A paper reader.
  const { setReaderTarget, openPapers, whenMounted } = await import("~/features/reader/api");
  setReaderTarget(projectId, "abernathy2020selecting", { page: 3 });
  openPapers(projectId, ["abernathy2020selecting", "corrigan2024segmentlevel", "ballard2020twotower"]);
  router.navigate({ kind: "reader", projectId, citekey: "abernathy2020selecting", mode: "paper" });
  await whenMounted("reader");
  await waitFor(() => document.querySelector<HTMLElement>('[data-reader-body] [aria-label="Paper pages"]'), 15_000);
  await sleep(1200);
  const reader = document.querySelector<HTMLElement>('[data-reader-body] [aria-label="Paper pages"]');
  if (!reader) throw new Error("reader column never appeared");
  const runs = [
    await runPinch(reader, "control", { steps: 36, wheelDelta: 8, wheelStep: 0.0025 }),
    await runPinch(reader, "gesture", { steps: 36, wheelDelta: 8, wheelStep: 0.0025 }),
    await runPinch(reader, "wheel", { steps: 36, wheelDelta: 8, wheelStep: 0.0025 }),
    await runPinch(reader, "mixed", { steps: 36, wheelDelta: 8, wheelStep: 0.0025 }),
    await runPinch(reader, "oneway", { steps: 24, wheelDelta: 8, wheelStep: 0.0025 }),
  ];
  phases.push({ place: "02A reader", runs });

  const aggregate = (pick: (r: PinchRun) => number) => round(phases.reduce((a, p) => a + p.runs.reduce((b, r) => b + pick(r), 0), 0));
  await finish(
    "pinch",
    {
      script: "pinch",
      project_id: projectId,
      phases,
      summary: {
        runs: phases.reduce((a, p) => a + p.runs.length, 0),
        steps: aggregate((r) => r.steps),
        frames: aggregate((r) => r.frame.frames),
        dropped: aggregate((r) => r.frame.dropped),
        jumps: aggregate((r) => r.frame.jumps),
        max_frame_ms: round(Math.max(0, ...phases.flatMap((p) => p.runs.map((r) => r.frame.max_frame_ms)))),
        settle_dropped: aggregate((r) => r.settle.dropped),
        settle_max_frame_ms: round(Math.max(0, ...phases.flatMap((p) => p.runs.map((r) => r.settle.max_frame_ms)))),
        settle_page_requests: aggregate((r) => r.settle_page_requests),
        long_tasks: aggregate((r) => r.long_tasks),
        max_long_task_ms: round(Math.max(0, ...phases.flatMap((p) => p.runs.map((r) => r.max_long_task_ms)))),
        page_requests_per_step: round(
          phases.flatMap((p) => p.runs).reduce((a, r) => a + r.page_requests_per_step, 0) / Math.max(1, phases.reduce((a, p) => a + p.runs.length, 0)),
        ),
        stuck_steps: aggregate((r) => r.stuck_steps),
        layout_steps: aggregate((r) => r.layout_steps),
      },
      budget: "no frame > 33 ms during the pinch; page images requested once after the gesture settles",
    },
    mark,
  );
}

// ── Soak ─────────────────────────────────────────────────────────────────────

type Mem = { app_mb: number | null; webview_mb: number | null; engine_mb: number | null; total_mb: number | null };

async function memory(): Promise<Mem | null> {
  const r = await call(commands.devPerfStats());
  if (!r.ok) return null;
  return { app_mb: r.data.app_mb, webview_mb: r.data.webview_mb, engine_mb: r.data.engine_mb, total_mb: r.data.total_mb };
}

function growthPct(start: Mem | null, end: Mem | null): number | null {
  const a = start?.total_mb ?? 0;
  const b = end?.total_mb ?? 0;
  if (a <= 0) return null;
  return Math.round(((b - a) / a) * 1000) / 10;
}

async function soak(ctx: ScreenContext, short: boolean) {
  const mark = ipcMark();
  const projectId = ctx.mainProject?.id ?? "demo";
  const projects: ProjectSummary[] = ctx.projects.length ? ctx.projects : [];
  const typeMs = short ? 20_000 : 600_000;

  // 1. open/close 50 papers
  const list = await call(
    commands.libraryList(projectId, { filter: "all", collection: null, sort: "added", reverse: false, search: null, scopes: [] }),
  );
  const keys = list.ok ? list.data.rows.map((r) => r.citekey).slice(0, 50) : [];
  const { openPaper, closeCurrentPaper } = await import("~/features/reader/api");
  await waitForShell();
  const memStart = await memory();
  const paperSamples: Mem[] = [];
  for (let i = 0; i < keys.length; i++) {
    openPaper(projectId, keys[i]!, { page: 0 });
    await sleep(350);
    closeCurrentPaper();
    await sleep(120);
    if (i % 10 === 9) {
      const m = await memory();
      if (m) paperSamples.push(m);
    }
  }
  router.reset(projectRoute(projectId, "manuscript"));
  const memAfterPapers = await memory();

  // 2. typing (10 min; --perf-short = 20 s)
  const target = await waitFor(() => document.querySelector<HTMLElement>(".cm-content"), 10_000);
  const paints: number[] = [];
  if (target) {
    target.focus();
    const started = performance.now();
    const monitor = startFrames();
    while (performance.now() - started < typeMs) {
      await typeRun(target, SENTENCE, 8, (ms) => paints.push(ms));
      await sleep(800);
    }
    crashGaps(monitor.stop());
  }
  const memAfterTyping = await memory();

  // 3. switch projects (20×, fewer when short)
  const switches = short ? 6 : 20;
  const others = projects.filter((p) => p.id !== projectId);
  for (let i = 0; i < switches && others.length; i++) {
    router.navigate(projectRoute(others[i % others.length]!.id, "library"));
    await sleep(250);
  }
  router.reset(projectRoute(projectId, "manuscript"));
  await sleep(1000);
  const memEnd = await memory();

  await finish(
    "soak",
    {
      script: "soak",
      short,
      project_id: projectId,
      papers: keys.length,
      typing_ms: typeMs,
      keystroke_to_paint: summarize(paints),
      project_switches: switches,
      memory: {
        start: memStart,
        after_papers: memAfterPapers,
        after_typing: memAfterTyping,
        end: memEnd,
        paper_samples: paperSamples,
        growth_pct: growthPct(memStart, memEnd),
      },
      budget: "app + webview ≤ 250 MB, engine ≤ 300 MB, no growth > 10 %",
    },
    mark,
  );
}

/** Frame gaps from the typing phase, for the soak report. */
function crashGaps(frames: number[]) {
  const jumps = frames.filter((g) => g >= JUMP_MS);
  if (jumps.length) console.warn(`[perf soak] ${jumps.length} frame jumps ≥ ${JUMP_MS} ms: ${jumps.map(round).join(" ")}`);
}

// ── Screens ──────────────────────────────────────────────────────────────────

async function scriptRun(name: string, run: () => Promise<void>) {
  try {
    await run();
  } catch (e) {
    console.error(`[perf ${name}]`, e);
    fail(name, e);
  }
}

const config = async () => {
  const r = await call(commands.devPerfConfig());
  return r.ok ? r.data : { script: null, short: false };
};

export function registerPerfScreens() {
  // Let the idle preload know a script owns the timer (motion must not see a chunk fetch).
  void call(commands.devPerfConfig()).then((r) => {
    if (r.ok && r.data.script) perfScriptActive.value = true;
  });
  registerScreen("perf-motion", {
    description: "Perf: §2 interactions → frames, dropped, max frame, jumps (.context/perf/motion.json)",
    route: (ctx) => projectRoute(pid(ctx), "manuscript"),
    setup: (ctx) => schedule(() => scriptRun("motion", () => motion(ctx))),
  });
  registerScreen("perf-scroll", {
    description: "Perf: scroll 10k virtual rows → fps, dropped frames",
    route: (ctx) => projectRoute(pid(ctx), "manuscript"),
    setup: () => schedule(() => scriptRun("scroll", () => scroll())),
  });
  registerScreen("perf-palette", {
    description: "Perf: ⌘K typing latency on demo data (10k items: crates/search bench)",
    route: (ctx) => projectRoute(pid(ctx), "manuscript"),
    setup: (ctx) => schedule(() => scriptRun("palette", () => paletteTyping(ctx))),
  });
  registerScreen("perf-typing", {
    description: "Perf: typing → keystroke → paint, frame gaps",
    route: (ctx) => projectRoute(pid(ctx), "manuscript"),
    setup: (ctx) => schedule(() => scriptRun("typing", () => typingScript(ctx))),
  });
  registerScreen("perf-preview", {
    description: "Perf: typing with live preview → key → page swap, compile ms",
    route: (ctx) => projectRoute(pid(ctx), "manuscript"),
    setup: (ctx) => schedule(() => scriptRun("preview", () => previewScript(ctx))),
  });
  registerScreen("perf-pinch", {
    description: "Perf: trackpad pinch (gesture + ctrl-wheel) in 03A preview, preview window and 02A reader",
    route: (ctx) => projectRoute(pid(ctx), "manuscript"),
    setup: (ctx) => schedule(() => scriptRun("pinch", () => pinchScript(ctx))),
  });
  registerScreen("perf-soak", {
    description: "Perf: soak (50 papers, typing, project switches) → memory growth",
    route: (ctx) => projectRoute(pid(ctx), "manuscript"),
    setup: (ctx) =>
      void config().then(({ short }) => schedule(() => scriptRun("soak", () => soak(ctx, short)))),
  });
}

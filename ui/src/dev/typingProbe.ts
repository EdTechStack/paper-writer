/**
 * Typing-stall probe (Issue 4c round 2, slice `freeze`). Deep links
 * `typing-perf-write`, `typing-perf-note`, `typing-perf-margin` type for 60 s
 * into the real editor at ~6 chars/s with sentence pauses and write a JSON
 * report to `.context/04/`:
 *
 * - main-thread long tasks (`PerformanceObserver` when WebKit has it) and rAF
 *   frame gaps (`> 100 ms` = a visible freeze),
 * - keystroke → editor paint (insertion → next animation frame),
 * - every IPC command (count, p50/p95/max) by wrapping the generated
 *   `commands` table (the object every view calls),
 * - backend event counts (Rust `dev_probe_stats`).
 *
 * An autosave and a GitHub backup push are forced inside the window (mid-
 * sentence, so the buffer is dirty).
 *
 * Test-only code: never registered in production builds.
 */

import { registerScreen, type ScreenContext } from "~/shell/screens";
import { call, commands, events, inTauri, type AppError } from "~/ipc/client";
import { setPerfSink, type PerfMark } from "~/lib/perfMarks";
import { ipcMark, ipcSince, installIpcInstrumentation } from "./ipcStats";

const DURATION_MS = 60_000;
const CHARS_PER_SEC = 6;
const SENTENCES = [
  "Retrieval augmented generation grounds answers in evidence from the library.",
  "The retriever selects passages that support the claim before decoding begins.",
  "A reranker then orders the candidates by relevance to the current question.",
  "This chapter compares dense and sparse retrieval on the same evaluation set.",
  "Long documents are chunked and each chunk keeps its section and page number.",
];

const sleep = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));

function waitFor<T>(fn: () => T | null, timeoutMs: number): Promise<T | null> {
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

// ── Statistics ───────────────────────────────────────────────────────────────

export function pct(values: readonly number[], p: number): number {
  if (!values.length) return 0;
  const s = [...values].sort((a, b) => a - b);
  return s[Math.min(s.length - 1, Math.floor(p * s.length))]!;
}

const round = (v: number) => Math.round(v * 10) / 10;

export function summarize(values: readonly number[]) {
  return {
    count: values.length,
    p50_ms: round(pct(values, 0.5)),
    p95_ms: round(pct(values, 0.95)),
    max_ms: round(values.length ? Math.max(...values) : 0),
  };
}

export function gapsOf(frames: readonly number[], min: number): number[] {
  return frames.filter((g) => g >= min);
}

// ── Instrumentation ─────────────────────────────────────────────────────────

type CmdRecord = { name: string; ms: number; start: number; end: number; ok: boolean };
type EventRecord = { name: string; at: number; ms: number };

const eventRecords: EventRecord[] = [];
/** Only a probe run records events (the wrappers exist for the whole session). */
let recording = false;

type EventLike = { listen: (cb: (e: { payload: unknown }) => unknown) => Promise<() => void> };

/** Wrap every generated event listener (called at import, before views register). */
function wrapEventListeners() {
  if (!inTauri) return;
  const evs = events as unknown as Record<string, EventLike>;
  for (const name of Object.keys(evs)) {
    const ev = evs[name];
    if (typeof ev?.listen !== "function") continue;
    const listen = ev.listen.bind(ev);
    ev.listen = (cb) =>
      listen((e) => {
        if (!recording) return cb(e);
        const at = performance.now();
        try {
          return cb(e);
        } finally {
          eventRecords.push({ name, at, ms: performance.now() - at });
        }
      });
  }
}

if (import.meta.env.DEV) {
  installIpcInstrumentation();
  wrapEventListeners();
}

// ── Main-thread monitors ────────────────────────────────────────────────────

type Monitor = {
  stop: () => void;
  frames: { gap: number; at: number }[];
  longTasks: number[];
  longTaskSupported: boolean;
};

function startMonitors(): Monitor {
  const frames: { gap: number; at: number }[] = [];
  const longTasks: number[] = [];
  let running = true;
  let last = performance.now();
  const tick = (t: number) => {
    if (!running) return;
    frames.push({ gap: t - last, at: t });
    last = t;
    requestAnimationFrame(tick);
  };
  requestAnimationFrame(tick);
  let observer: PerformanceObserver | null = null;
  const longTaskSupported = PerformanceObserver.supportedEntryTypes?.includes("longtask") === true;
  if (longTaskSupported) {
    observer = new PerformanceObserver((list) => {
      for (const e of list.getEntries()) longTasks.push(e.duration);
    });
    observer.observe({ type: "longtask" });
  }
  return {
    stop: () => {
      running = false;
      observer?.disconnect();
    },
    frames,
    longTasks,
    longTaskSupported,
  };
}

// ── Target editor ───────────────────────────────────────────────────────────

type Target = { el: HTMLElement };

/** The focused-able CodeMirror content element of a selector (read-only mirrors are skipped). */
function findEditable(selector: string): HTMLElement | null {
  for (const el of document.querySelectorAll<HTMLElement>(selector)) {
    if (el.isContentEditable) return el;
  }
  return null;
}

/** Put the caret at the end of the document (CM state, not the DOM selection). */
async function caretToEnd(el: HTMLElement) {
  el.focus();
  const { EditorView } = await import("@codemirror/view");
  const view = EditorView.findFromDOM(el);
  if (view) {
    view.focus();
    view.dispatch({ selection: { anchor: view.state.doc.length }, scrollIntoView: true });
  }
}

/** Insert one character through the DOM input path (fallback for a build without `dev_key`). */
function insertChar(el: HTMLElement, ch: string): boolean {
  el.focus();
  const before = el.textContent?.length ?? 0;
  document.execCommand("insertText", false, ch);
  if ((el.textContent?.length ?? 0) !== before) return true;
  return el.dispatchEvent(
    new InputEvent("beforeinput", { inputType: "insertText", data: ch, bubbles: true, cancelable: true }),
  );
}

/** Real key press through NSEvent; returns false when the build/webview has no native keys. */
async function nativeKey(el: HTMLElement, ch: string): Promise<boolean> {
  const before = el.textContent?.length ?? 0;
  el.focus();
  const r = await call(commands.devKey(ch));
  return r.ok && (el.textContent?.length ?? 0) !== before;
}

/** Wait for the next animation frame: the char is painted at the end of it. */
function nextFrame(started: number): Promise<number> {
  return new Promise((resolve) => requestAnimationFrame(() => resolve(performance.now() - started)));
}

// ── Probe run ───────────────────────────────────────────────────────────────

type Forced = { at_ms: number; what: string; ms: number; result: string };

async function runProbe(screen: string, editor: string, target: Target, projectId: string) {
  await caretToEnd(target.el);
  // Warm start: the first preview pages (and their images) load before the run so
  // the report measures typing, not the screen's first paint.
  await sleep(1000);
  const cmdMark = ipcMark();
  eventRecords.length = 0;
  const marks: PerfMark[] = [];
  setPerfSink((m) => marks.push(m));
  recording = true;

  const monitor = startMonitors();
  const started = performance.now();
  const paints: number[] = [];
  const forced: Forced[] = [];
  let chars = 0;
  let nativeKeys = 0;
  let nativeFailures = 0;
  let si = 0;

  const force = async (what: string, run: () => Promise<string>) => {
    const at = Math.round(performance.now() - started);
    const t = performance.now();
    const result = await run().catch((e: unknown) => `error: ${String(e)}`);
    forced.push({ at_ms: at, what, ms: round(performance.now() - t), result });
  };

  while (performance.now() - started < DURATION_MS) {
    const sentence = SENTENCES[si++ % SENTENCES.length]! + " ";
    for (const ch of sentence) {
      if (performance.now() - started >= DURATION_MS) break;
      const key = performance.now();
      if (!target.el.isConnected) {
        // View switched/re-rendered: find it again and keep the caret at the end.
        const again = findEditable(selectors[editor]!);
        if (!again) break;
        target.el = again;
        await caretToEnd(again);
      }
      if (await nativeKey(target.el, ch)) nativeKeys++;
      else {
        nativeFailures++;
        insertChar(target.el, ch);
      }
      chars++;
      paints.push(await nextFrame(key));
      const wait = 1000 / CHARS_PER_SEC - (performance.now() - key);
      if (wait > 0) await sleep(wait);
    }
    // A short think-pause, like writing a sentence and stopping.
    const pause = 1200 + (si % 3) * 400;
    const elapsed = performance.now() - started;
    if (elapsed < DURATION_MS) await sleep(Math.min(pause, DURATION_MS - elapsed));

    const at = performance.now() - started;
    // Older builds lack some commands; the probe runs on both.
    type Ext = {
      backupNow?: (id: string) => Promise<{ status: "ok"; data: { state: string } } | { status: "error"; error: AppError }>;
    };
    const ext = commands as unknown as Ext;
    if (!forced.some((f) => f.what === "autosave") && at > 16_000 && at < 30_000) {
      await force("autosave", async () => {
        const r = await call(commands.devProbeAutosave(projectId));
        return r.ok ? r.data || "no changes" : r.error.message;
      });
    }
    if (!forced.some((f) => f.what === "backup") && at > 36_000 && at < 48_000) {
      await force("backup", async () => {
        if (!ext.backupNow) return "no backup in this build";
        const r = await call(ext.backupNow(projectId));
        return r.ok ? r.data.state : r.error.message;
      });
    }
  }

  // One last settle frame, then stop (trailing work still lands in the report).
  await sleep(250);
  monitor.stop();
  recording = false;
  setPerfSink(null);

  const frames = monitor.frames.map((f) => f.gap);
  const stalls = monitor.frames
    .filter((f) => f.gap >= 100)
    .map((f) => {
      const start = f.at - f.gap;
      const near = eventRecords
        .filter((r) => r.at >= start - 100 && r.at <= f.at + 100)
        .map((r) => r.name);
      return {
        at_ms: Math.round(f.at - started),
        start_ms: Math.round(start - started),
        gap_ms: round(f.gap),
        events_near: [...new Set(near)],
      };
    });

  // Named synchronous work (text layer, page mounts): the main-thread suspects
  // a frame gap can be attributed to.
  const byMark = new Map<string, PerfMark[]>();
  for (const m of marks) {
    const l = byMark.get(m.name) ?? [];
    l.push(m);
    byMark.set(m.name, l);
  }
  const markReport = [...byMark.entries()]
    .map(([name, list]) => {
      const durs = list.map((m) => m.ms);
      return {
        name,
        over_16ms: durs.filter((d) => d >= 16).length,
        ...summarize(durs),
      };
    })
    .sort((a, b) => b.max_ms - a.max_ms);
  const slowMarks = marks
    .filter((m) => m.ms >= 16)
    .map((m) => ({ at_ms: Math.round(m.at - started), name: m.name, ms: round(m.ms) }))
    .slice(0, 100);

  // Synchronous listener cost per event: what actually blocks the main thread.
  const byEvent = new Map<string, EventRecord[]>();
  for (const r of eventRecords) {
    const l = byEvent.get(r.name) ?? [];
    l.push(r);
    byEvent.set(r.name, l);
  }
  const eventReport = [...byEvent.entries()]
    .map(([name, list]) => {
      const durs = list.map((r) => r.ms);
      return {
        name,
        at_ms_first: Math.round(list[0]!.at - started),
        over_16ms: durs.filter((d) => d >= 16).length,
        ...summarize(durs),
      };
    })
    .sort((a, b) => b.p95_ms - a.p95_ms || b.count - a.count);
  const slowEvents = eventRecords
    .filter((r) => r.ms >= 16)
    .map((r) => ({ at_ms: Math.round(r.at - started), name: r.name, ms: round(r.ms) }))
    .slice(0, 100);

  const byCmd = new Map<string, CmdRecord[]>();
  for (const r of ipcSince(cmdMark)) {
    const l = byCmd.get(r.name) ?? [];
    l.push(r);
    byCmd.set(r.name, l);
  }
  const cmdReport = [...byCmd.entries()]
    .map(([name, list]) => {
      const durs = list.map((r) => r.ms);
      return {
        name,
        total_ms: round(durs.reduce((a, b) => a + b, 0)),
        ...summarize(durs),
      };
    })
    .sort((a, b) => b.total_ms - a.total_ms);

  let backendEvents: unknown = null;
  const hasStats = typeof (commands as unknown as Record<string, unknown>).devProbeStats === "function";
  if (hasStats) {
    const r = await call(commands.devProbeStats());
    if (r.ok) {
      try {
        backendEvents = JSON.parse(r.data);
      } catch {
        backendEvents = r.data;
      }
    }
  }

  const report = {
    screen,
    editor,
    project_id: projectId,
    duration_ms: round(performance.now() - started),
    chars_inserted: chars,
    native_keys: { used: nativeKeys, fallback: nativeFailures },
    long_tasks: {
      supported: monitor.longTaskSupported,
      over_100ms: monitor.longTasks.filter((d) => d >= 100).length,
      ...summarize(monitor.longTasks),
    },
    frame_gaps: {
      count: frames.length,
      over_50ms: frames.filter((g) => g >= 50).length,
      over_100ms: frames.filter((g) => g >= 100).length,
      max_ms: round(frames.length ? Math.max(...frames) : 0),
      stalls,
    },
    paint: {
      ...summarize(paints),
      over_33ms: paints.filter((p) => p > 33).length,
    },
    work_marks: markReport,
    slow_marks: slowMarks,
    event_listeners: eventReport,
    slow_events: slowEvents,
    commands: cmdReport,
    backend_events: backendEvents,
    forced,
  };
  return report;
}

// ── Screens ─────────────────────────────────────────────────────────────────

const selectors: Record<string, string> = {
  write: ".cm-content",
  note: '.cm-content[aria-label="Note text"]',
  margin: 'section[aria-label="Summary"] .cm-content',
};

const pid = (ctx: ScreenContext) => ctx.mainProject?.id ?? "demo";

async function writeTarget(pane: "preview" | "focus" = "preview"): Promise<Target | null> {
  const { whenManuscript } = await import("~/features/write/manuscriptApi");
  const id = (await import("~/shell/stores")).projects.list.find((p) => p.engine === "typst")?.id;
  if (!id) return null;
  const api = await whenManuscript(id);
  if (!api) return null;
  api.setPane(pane);
  api.open("chapters/03-retrieval.typ");
  const el = await waitFor(() => findEditable(selectors.write!), 12_000);
  return el ? { el } : null;
}

async function noteTarget(): Promise<Target | null> {
  const el = await waitFor(() => findEditable(selectors.note!), 12_000);
  return el ? { el } : null;
}

async function marginTarget(): Promise<Target | null> {
  const el = await waitFor(() => findEditable(selectors.margin!), 15_000);
  return el ? { el } : null;
}

async function screenRun(
  screen: string,
  editor: "write" | "note" | "margin",
  ctx: ScreenContext,
  pane: "preview" | "focus" = "preview",
) {
  const projectId = pid(ctx);
  const target =
    editor === "write" ? await writeTarget(pane) : editor === "note" ? await noteTarget() : await marginTarget();
  if (!target) {
    await call(commands.devE2eResult(false, `${screen}: editor never became editable`));
    return;
  }
  try {
    const report = await runProbe(screen, editor, target, projectId);
    const r = await call(commands.devTypingReport(screen, JSON.stringify(report, null, 2)));
    const where = r.ok ? r.data : r.error.message;
    await call(commands.devE2eResult(true, `${screen}: ${where}`));
  } catch (e) {
    await call(commands.devE2eResult(false, `${screen}: ${String(e)}`));
  }
}

export function registerTypingProbeScreens() {
  registerScreen("typing-perf-write", {
    description: "Typing probe: 60 s into the Typst editor, JSON report + autosave + backup",
    route: (ctx) => ({ kind: "project", projectId: pid(ctx), view: "manuscript" }),
    setup: (ctx) => screenRun("typing-perf-write", "write", ctx),
  });
  // Attribution run: the same typing without the live preview pane.
  registerScreen("typing-perf-write-plain", {
    description: "Typing probe: 60 s into the Typst editor with the preview pane closed (attribution)",
    route: (ctx) => ({ kind: "project", projectId: pid(ctx), view: "manuscript" }),
    setup: (ctx) => screenRun("typing-perf-write-plain", "write", ctx, "focus"),
  });
  registerScreen("typing-perf-note", {
    description: "Typing probe: 60 s into a note body, JSON report + autosave + backup",
    route: (ctx) => ({ kind: "project", projectId: pid(ctx), view: "notes" }),
    setup: (ctx) => screenRun("typing-perf-note", "note", ctx),
  });
  registerScreen("typing-perf-margin", {
    description: "Typing probe: 60 s into the reader's paper-note summary, JSON report + autosave + backup",
    route: (ctx) => ({ kind: "reader", projectId: pid(ctx), citekey: "abernathy2020selecting", mode: "paper" }),
    setup: (ctx) => screenRun("typing-perf-margin", "margin", ctx),
  });
}

/**
 * Dev build only: Perf HUD (⌃⌥⌘P, overview §9 / Issue 5 §3.1). ⌥⌘P stays
 * "Open Preview in New Window".
 *
 * Shows the numbers the budgets are written in: fps, long tasks, IPC p50/p95,
 * the last compile time, keystroke → visible preview (from the preview probe)
 * and process memory (app / webview / engine, via `dev_perf_stats`).
 *
 * Mounted once from `main.tsx`; it only starts observers when opened, so a
 * normal dev session pays nothing.
 */

import { createSignal, For, onCleanup, Show, type Component } from "solid-js";
import { render } from "solid-js/web";
import { Toggle } from "~/components/Toggle";
import { motionTimeScale, setMotionTimeScale } from "~/design/motion";
import { call, commands, events, inTauri, type CompileEvent, type PerfStats } from "~/ipc/client";
import { ipcBreakdown, ipcRecords, summarize } from "./ipcStats";
import s from "./PerfHud.module.css";

const [open, setOpen] = createSignal(false);

const fmt = (v: number | null | undefined, digits = 1) => (v != null && Number.isFinite(v) ? v.toFixed(digits) : "–");

/** ⌃⌥⌘P in a dev build (⌥⌘P is the preview window). Ignores repeats so holding the keys does not flicker. */
export function isPerfHudShortcut(e: KeyboardEvent): boolean {
  if (!e.ctrlKey || !e.altKey || !e.metaKey || e.shiftKey || e.repeat) return false;
  // `code` stays KeyP on every layout; `key` may carry the Option character.
  return e.code === "KeyP" || e.key === "p" || e.key === "P";
}

/** Mount the HUD; call once at boot in a dev build. */
export function installPerfHud() {
  if (!import.meta.env.DEV || !inTauri) return;
  const onKey = (e: KeyboardEvent) => {
    if (!isPerfHudShortcut(e)) return;
    e.preventDefault();
    // ⌃⌥⌘P must not also reach the ⌥⌘P preview binding (Ctrl is a don't-care there).
    e.stopPropagation();
    setOpen((v) => !v);
  };
  window.addEventListener("keydown", onKey, { capture: true });
  mountHost();
}

let hostMounted = false;
function mountHost() {
  if (hostMounted) return;
  hostMounted = true;
  const el = document.createElement("div");
  el.dataset.perfHud = "";
  document.body.append(el);
  render(() => <Show when={open()}>{<PerfHud />}</Show>, el);
}

export const PerfHud: Component = () => {
  const [fps, setFps] = createSignal(0);
  const [longTasks, setLongTasks] = createSignal<number[]>([]);
  const [compile, setCompile] = createSignal<CompileEvent | null>(null);
  const [samples, setSamples] = createSignal<number[]>([]);
  const [memory, setMemory] = createSignal<PerfStats | null>(null);
  const [error, setError] = createSignal<string | null>(null);
  const [slowMotion, setSlowMotion] = createSignal(motionTimeScale() > 1);

  let frames = 0;
  let windowStart = performance.now();
  let raf = 0;
  let running = true;
  const tick = (t: number) => {
    if (!running) return;
    frames++;
    if (t - windowStart >= 1000) {
      setFps(Math.round((frames * 1000) / (t - windowStart)));
      frames = 0;
      windowStart = t;
    }
    raf = requestAnimationFrame(tick);
  };
  raf = requestAnimationFrame(tick);

  const observer = PerformanceObserver.supportedEntryTypes?.includes("longtask")
    ? new PerformanceObserver((list) => {
        const next = list.getEntries().map((e) => Math.round(e.duration));
        setLongTasks((prev) => [...prev, ...next].slice(-50));
      })
    : null;
  observer?.observe({ type: "longtask" });
  const longTaskSupported = observer !== null;

  let preview: { stats: () => { n: number; p50: number; p95: number } } | null = null;
  void import("~/features/write/seams").then((m) => {
    preview = m.perfProbe;
    const timer = setInterval(() => {
      if (running) setSamples(preview ? [preview.stats().p50, preview.stats().p95, preview.stats().n] : []);
    }, 500);
    onCleanup(() => clearInterval(timer));
  });

  let unlisten: (() => void) | undefined;
  if (inTauri) {
    void events.engineCompiled.listen((e) => setCompile(e.payload)).then((fn) => (unlisten = fn));
  }

  const pollMemory = async () => {
    if (!running) return;
    const r = await call(commands.devPerfStats());
    if (r.ok) {
      setMemory(r.data);
      setError(null);
    } else setError(r.error.message);
  };
  void pollMemory();
  const memoryTimer = setInterval(() => void pollMemory(), 2000);

  onCleanup(() => {
    running = false;
    cancelAnimationFrame(raf);
    observer?.disconnect();
    unlisten?.();
    clearInterval(memoryTimer);
  });

  const ipc = () => summarize(ipcRecords().map((r) => r.ms));
  const slowest = () => ipcBreakdown().slice(0, 3);
  const previewStats = () => (samples().length === 3 ? { p50: samples()[0]!, p95: samples()[1]!, n: samples()[2]! } : null);

  return (
    <section class={s.hud} aria-label="Performance HUD">
      <header class={s.head}>
        <span class={s.title}>Perf</span>
        <button type="button" class={s.close} onClick={() => setOpen(false)} aria-label="Close performance HUD">
          ⌃⌥⌘P
        </button>
      </header>
      <dl class={s.grid}>
        <dt>fps</dt>
        <dd>{fps()}</dd>
        <dt>long tasks</dt>
        <dd>
          {longTaskSupported ? `${longTasks().length} · max ${longTasks().length ? Math.max(...longTasks()) : 0} ms` : "n/a"}
        </dd>
        <dt>IPC p50 / p95</dt>
        <dd>
          {fmt(ipc().p50_ms)} / {fmt(ipc().p95_ms)} ms <span class={s.dim}>({ipc().count})</span>
        </dd>
        <dt>compile</dt>
        <dd>{compile() ? `${compile()!.duration_ms} ms${compile()!.stale ? " (stale)" : ""}` : "–"}</dd>
        <dt>key → preview</dt>
        <dd>
          {previewStats()
            ? `p50 ${fmt(previewStats()!.p50)} · p95 ${fmt(previewStats()!.p95)} ms (${previewStats()!.n})`
            : "–"}
        </dd>
        <dt>memory</dt>
        <dd>
          {memory()
            ? `${fmt(memory()!.total_mb)} MB · app ${fmt(memory()!.app_mb)} · web ${fmt(memory()!.webview_mb)} · engine ${fmt(memory()!.engine_mb)}`
            : error() || "–"}
        </dd>
      </dl>
      <div class={s.switchRow}>
        <Toggle
          size="sm"
          label="Slow motion ×5"
          checked={slowMotion()}
          onChange={(value) => {
            setSlowMotion(value);
            setMotionTimeScale(value ? 5 : 1);
          }}
        />
        <span>Slow motion ×5</span>
      </div>
      <Show when={slowest().length}>
        <div class={s.slow}>
          <For each={slowest()}>
            {(c) => (
              <span>
                {c.name} {fmt(c.p95_ms)} ms
              </span>
            )}
          </For>
        </div>
      </Show>
    </section>
  );
};

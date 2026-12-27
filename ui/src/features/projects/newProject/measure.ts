/** Dev-only measurement: click → new page on the warm Typst engine (18F kind cards). */
import { call, commands, type ProjectKind } from "~/ipc/client";
import { flowPreview, flowPreviewVersion } from "./preview";

const sleep = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));
const raf = () => new Promise<void>((r) => requestAnimationFrame(() => r()));
const round = (v: number) => Math.round(v * 10) / 10;

async function waitFor<T>(fn: () => T | null | undefined, ms: number): Promise<T | null> {
  const start = performance.now();
  while (performance.now() - start < ms) {
    const v = fn();
    if (v) return v;
    await sleep(16);
  }
  return null;
}

async function clickKind(kind: ProjectKind): Promise<number> {
  const el = document.querySelector<HTMLElement>(`[data-step-page="kind"] [data-kind="${kind}"]`);
  if (!el) throw new Error(`kind card ${kind} not found`);
  const before = flowPreviewVersion();
  const started = performance.now();
  el.click();
  while (flowPreviewVersion() === before) {
    if (performance.now() - started > 10000) throw new Error("preview did not change");
    await sleep(1);
  }
  await raf();
  await raf();
  return performance.now() - started;
}

export async function runNewProjectPerf(): Promise<void> {
  try {
    const ready = await waitFor(
      () =>
        document.querySelector('[data-step-page="kind"] [data-kind="paper"]') &&
        flowPreview()?.live &&
        flowPreviewVersion() > 0,
      20000,
    );
    if (!ready) throw new Error("live preview never appeared");
    await sleep(300);
    // warm: plain-report compiles once, the next clicks reuse the warm engine
    await clickKind("paper");
    await sleep(200);
    const order: ProjectKind[] = ["seminar-report", "paper", "seminar-report", "paper", "seminar-report"];
    const runs: number[] = [];
    for (const kind of order) {
      runs.push(round(await clickKind(kind)));
      await sleep(250);
    }
    const sorted = [...runs].sort((a, b) => a - b);
    const median = sorted[Math.floor(sorted.length / 2)] ?? 0;
    const report = {
      script: "new-project-preview",
      engine: "typst",
      state: "warm",
      runs_ms: runs,
      median_ms: median,
      limit_ms: 300,
      pass: median <= 300,
      measured: "click on a kind card → new preview decoded and painted (2 rAF)",
    };
    await call(commands.devPerfReport("new-project-preview", JSON.stringify(report, null, 2)));
  } catch (e) {
    await call(commands.devPerfReport("new-project-preview", JSON.stringify({ error: String(e) }, null, 2)));
  }
}

/**
 * "Page visible after navigation" timings (overview §9: ≤ 50 ms cached tile,
 * ≤ 120 ms cold). The reader marks a navigation (`markNavigation(page)`); the
 * page reports when its low-res image and its sharp tiles are on screen.
 * Samples are kept for the dev console (`window.__readerPerf`) and the report.
 */
export type PageVisibleSample = { page: number; kind: "low" | "tiles"; ms: number };

let pending: { page: number; t0: number; low: boolean } | null = null;
const samples: PageVisibleSample[] = [];

export function markNavigation(page: number) {
  pending = { page, t0: performance.now(), low: false };
}

export function notePageVisible(page: number, kind: "low" | "tiles") {
  if (!pending || pending.page !== page) return;
  if (kind === "low" && pending.low) return;
  const ms = Math.round((performance.now() - pending.t0) * 10) / 10;
  samples.push({ page, kind, ms });
  if (samples.length > 200) samples.shift();
  if (import.meta.env.DEV) console.info(`[reader] page ${page + 1} visible (${kind}) in ${ms} ms`);
  if (kind === "low") pending.low = true;
  else pending = null;
}

export function readerPerfSamples(): readonly PageVisibleSample[] {
  return samples;
}

if (typeof window !== "undefined") (window as unknown as { __readerPerf: () => readonly PageVisibleSample[] }).__readerPerf = readerPerfSamples;

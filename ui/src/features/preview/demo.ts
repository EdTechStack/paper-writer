/**
 * Demo pages for the isolated `preview-gallery` deep links (no engine needed):
 * A4 pages as data: SVGs that look like the 03A thesis page, and a fake
 * write-session store. Dev tooling only.
 */
import { createSignal } from "solid-js";
import type { CompileEvent, EngineState, PageInfo, PageTextDto, TextRunDto } from "~/ipc/client";
import type { WriteSessionStore } from "~/features/write/session";
import type { SyncBox } from "./layout";

const W = 595.28;
const H = 841.89;

function esc(t: string) {
  return t.replace(/&/g, "&amp;").replace(/</g, "&lt;");
}

/** Fake paragraph: justified-looking lines of grey-black text blocks are too abstract, so use words. */
const PROSE =
  "Retrieval-augmented models condition generation on passages fetched at inference time, which makes their knowledge easier to update and to verify than knowledge stored implicitly in the weights of a language model.";

/** Text drawn on the current demo page, mirrored into its `PageTextDto` (`demoPageText`). */
let sink: TextRunDto[] | null = null;

function run(text: string, x: number, baseline: number, size: number, width: number) {
  if (!sink) return;
  const chars = Array.from(text);
  sink.push({
    text,
    x_pt: x,
    y_pt: baseline - size * 0.8,
    width_pt: width,
    height_pt: size * 1.2,
    baseline_pt: baseline,
    size_pt: size,
    char_x: chars.map((_, i) => (i * width) / chars.length),
    line: sink.length,
    source: null,
  });
}

function lines(x: number, y: number, n: number, width: number, size = 11.5, lead = 16.5): string {
  const words = PROSE.split(" ");
  let out = "";
  let w = 0;
  for (let i = 0; i < n; i++) {
    let line = "";
    while (line.length < width / (size * 0.47)) line += words[w++ % words.length] + " ";
    const len = i === n - 1 ? width * 0.6 : width;
    run(line.trim(), x, y + i * lead, size, len);
    out += `<text x="${x}" y="${y + i * lead}" font-size="${size}" textLength="${len}" lengthAdjust="spacing">${esc(line.trim())}</text>`;
  }
  return out;
}

/** Selectable text of a demo page (body lines; headings and title page are left out). */
export function demoPageText(page: number, hash: string): PageTextDto {
  sink = [];
  demoPageSvg(page, parseInt(hash.slice(-1), 16) % 2);
  const runs = sink;
  sink = null;
  return { page, hash, runs };
}

export function demoPageSvg(page: number, variant = 0): string {
  const n = page + 1;
  const left = 67;
  const tw = W - 2 * left;
  let body: string;
  if (page === 0) {
    for (const [t, y, size] of [
      ["When to Retrieve: Adaptive Retrieval", 290, 22],
      ["for Grounded Language Generation", 318, 22],
      ["Lena Hoffmann", 356, 14],
    ] as const) {
      const w = t.length * size * 0.5;
      run(t, W / 2 - w / 2, y, size, w);
    }
    body = `<text x="${W / 2}" y="250" font-size="10" letter-spacing="2" text-anchor="middle" fill="#3a3a3c">MASTER’S THESIS IN INFORMATION SYSTEMS</text>
<text x="${W / 2}" y="290" font-size="22" font-weight="700" text-anchor="middle">When to Retrieve: Adaptive Retrieval</text>
<text x="${W / 2}" y="318" font-size="22" font-weight="700" text-anchor="middle">for Grounded Language Generation</text>
<text x="${W / 2}" y="356" font-size="14" text-anchor="middle">Lena Hoffmann</text>
<text x="${left}" y="700" font-size="10" fill="#6e6e73">Supervisor</text><text x="${left + 110}" y="700" font-size="10">Prof. Dr. Anna Weber</text>
<text x="${left}" y="716" font-size="10" fill="#6e6e73">Submission date</text><text x="${left + 110}" y="716" font-size="10">14 February 2027</text>`;
  } else {
    const head = `<text x="${left}" y="56" font-size="10" font-style="italic">3 Retrieval Strategies</text><text x="${W - left}" y="56" font-size="10" text-anchor="end">${n}</text><line x1="${left}" x2="${W - left}" y1="62" y2="62" stroke="#1d1d1f" stroke-width="0.5"/>`;
    const chapterStart = page === 22;
    const top = chapterStart ? 210 : 100;
    body =
      head +
      (chapterStart
        ? `<text x="${left}" y="120" font-size="12" letter-spacing="1.5" fill="#6e6e73">CHAPTER 3</text><text x="${left}" y="156" font-size="29" font-weight="700">Retrieval Strategies</text>`
        : "") +
      lines(left, top, 4, tw) +
      `<text x="${left}" y="${top + 86}" font-size="14" font-weight="700">3.${(page % 4) + 1} Sequence- vs. token-level retrieval${variant ? " (revised)" : ""}</text>` +
      lines(left, top + 116, 9, tw) +
      lines(left, top + 290, 12, tw) +
      `<line x1="${left}" x2="${left + 160}" y1="760" y2="760" stroke="#c7c7cc" stroke-width="0.5"/><text x="${left}" y="776" font-size="9.5" fill="#3a3a3c">¹ Granularity follows the terminology of Corrigan et al. (2024).</text>`;
  }
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${W}" height="${H}" viewBox="0 0 ${W} ${H}" font-family="Libertinus Serif, Iowan Old Style, Georgia, serif" fill="#1d1d1f"><rect width="${W}" height="${H}" fill="#fff"/>${body}</svg>`;
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
}

const hash = (page: number, variant: number) => (page * 2654435761 + variant).toString(16).padStart(32, "0").slice(-32);

export function demoPages(count = 42, variant = 0): PageInfo[] {
  return Array.from({ length: count }, (_, i) => ({ hash: hash(i, variant), width_pt: W, height_pt: H }));
}

/** Resolve demo hashes back to page SVGs (`hash` encodes the variant in its last digit). */
export function demoUrl(_projectId: string, page: number, h: string): string {
  return demoPageSvg(page, parseInt(h.slice(-1), 16) % 2);
}

/** The 03A sync bar: last paragraph line of page 23 ("…Tessera [2]|"). */
export const DEMO_BAR: SyncBox = { page: 22, x_pt: 67, top_pt: 447, bottom_pt: 486 };

export function demoSession(projectId: string, opts: { stale?: boolean; builtAt?: string; engineInstalled?: boolean; typstVersion?: string } = {}): WriteSessionStore & {
  setCompile: (e: CompileEvent) => void;
} {
  const [compile, setCompile] = createSignal<CompileEvent | null>({
    project_id: projectId,
    rev: 1,
    ok: !opts.stale,
    duration_ms: 38,
    pages: demoPages(),
    diagnostics: [],
    errors: opts.stale ? 1 : 0,
    warnings: 0,
    stale: !!opts.stale,
    built_at: opts.builtAt ?? null,
  });
  const [status] = createSignal<EngineState>("idle");
  return {
    projectId,
    info: () => ({
      project_id: projectId,
      root: "main.typ",
      files: [],
      engine_installed: opts.engineInstalled ?? true,
      typst_version: opts.typstVersion ?? "0.15.1",
      engine_version: "0.14.1",
      last_compile: null,
    }) as unknown as ReturnType<WriteSessionStore["info"]>,
    error: () => null,
    compile,
    status,
    packages: () => [],
    diagnostics: () => [],
    reload: async () => {},
    setCompile,
  };
}

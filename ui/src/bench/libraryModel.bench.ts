/**
 * UI micro-benchmarks (`vitest bench`): the pure model work done per keystroke
 * and per render in the Library (10k rows) and the preview layout (42 pages).
 * These are not the frame budgets — `--perf-script` measures those in the real
 * webview — but they catch accidental O(n²) loops in the hot helpers.
 */

import { test } from "vitest";
import type { PaperRow } from "~/ipc/client";
import { dedupeAcrossProjects, segments, sortPapers } from "~/features/library/model";
import { computeLayout, rowWindow, visiblePages, type PageDims } from "~/features/preview/layout";

const words = ["retrieval", "augmented", "generation", "granularity", "adaptive", "reranker", "evidence", "chapter"];

function rows(n: number): PaperRow[] {
  return Array.from({ length: n }, (_, i) => ({
    project_id: i % 3 === 0 ? "p2" : "p1",
    citekey: `paper${i}`,
    title: `${words[i % words.length]} ${words[(i * 3) % words.length]} ${i}`,
    authors_short: "Abernathy, Ferraro, Hargrove, et al.",
    year: 2016 + (i % 9),
    venue: "NeurIPS",
    reading: i % 4 === 0 ? "done" : i % 3 === 0 ? "in_progress" : "unread",
    percent: i % 101,
    cited_in: [],
    highlight_count: i % 7,
    note_count: i % 5,
    added: "2026-11-02T09:00:00Z",
    thumb_url: null,
    has_pdf: true,
    attachment_status: "present",
    pdf_sha: null,
    is_new: false,
    needs_review: false,
    project_title: null,
    search_match: null,
  }));
}

const tenK = rows(10_000);

test("library model (10k rows)", async ({ bench }) => {
  await Promise.all([
    bench("sort by title", () => {
      sortPapers(tenK, { col: "title", dir: "asc" });
    }).run(),
    bench("sort by year, desc", () => {
      sortPapers(tenK, { col: "year", dir: "desc" });
    }).run(),
    bench("dedupe across projects", () => {
      dedupeAcrossProjects(tenK);
    }).run(),
    bench("mark 3 ranges in a title", () => {
      segments("Retrieval augmented generation with adaptive reranking", [
        [0, 9],
        [10, 19],
        [31, 39],
      ]);
    }).run(),
  ]);
});

const dims: PageDims = { width_pt: 595, height_pt: 842 };
const pages = Array.from({ length: 42 }, (_, i) => ({ page: i, dims }));
const options = {
  scale: 1,
  columns: 1 as const,
  gap: 24,
  padTop: 24,
  padBottom: 24,
  padX: 24,
  viewportWidth: 900,
  viewportHeight: 700,
};

test("preview layout (42 pages)", async ({ bench }) => {
  await Promise.all([
    bench("compute layout at 100 %", () => {
      computeLayout(pages, options);
    }).run(),
    bench("visible pages in a 700 px viewport", () => {
      visiblePages(computeLayout(pages, options), 8000, 700);
    }).run(),
    bench("row window for a 700 px viewport", () => {
      rowWindow(computeLayout(pages, options), 8000, 8700, 40);
    }).run(),
  ]);
});

/**
 * Built-in grouped `@` provider (Issue 2b §B3, priority 5: above typst-ide's
 * labels at 0, below Issue 3's library provider at 10).
 *
 * Groups, in order: **References** (`bib_entries`, cached per project, refreshed
 * on `fs://changed` of a `.bib` file), then **Chapters**, **Sections**,
 * **Figures**, **Tables**, **Equations**, **Listings** from
 * `engine_document_info` (cached per compile rev). Only labelled targets are
 * insertable (`@label`). Rows are fuzzy-ranked inside their group (`fuzzy.ts`);
 * ties prefer targets near the open chapter. Empty groups are hidden.
 *
 * `@` alone shows the first five references and the chapters; once something
 * is typed every group shows its best matches (References ≤ 8, others ≤ 3).
 */
import { t } from "~/i18n";
import {
  call,
  commands,
  events,
  inTauri,
  type BibEntryDto,
  type DocumentInfoDto,
  type HeadingDto,
} from "~/ipc/client";
import { KEY_LABELS } from "~/shell/keyboardMap";
import type {
  CompletionGroup,
  CompletionProvider,
  CompletionRequest,
  CompletionResponse,
  CompletionRow,
} from "../../seams";
import { writeSession } from "../../session";
import { rankMatches, type MatchFields } from "./fuzzy";

export const REFS_PROVIDER_ID = "refs";
export const REFS_PRIORITY = 5;
export const REFS_HINTS = `↑↓ select · ${KEY_LABELS.enter} cite · esc`;

/** `@key` typed after a space, bracket or line start (not inside `name@host`). */
export const REFS_TRIGGER = /(?:^|[^\w@])@([\w:.-]*)$/u;

export const GROUP = {
  references: "References",
  chapters: "Chapters",
  sections: "Sections",
  figures: "Figures",
  tables: "Tables",
  equations: "Equations",
  listings: "Listings",
} as const;

/** Rows per group: `@` alone vs. typed query. */
const LIMIT_EMPTY: Partial<Record<string, number>> = { [GROUP.references]: 5, [GROUP.chapters]: 50 };
const LIMIT_TYPED: Partial<Record<string, number>> = { [GROUP.references]: 8 };
const LIMIT_TYPED_DEFAULT = 3;

export type RefsDeps = {
  bibEntries: (projectId: string) => Promise<BibEntryDto[] | null>;
  documentInfo: (projectId: string) => Promise<DocumentInfoDto | null>;
  /** Current compile rev (document info is cached per rev). */
  compileRev: (projectId: string) => number | null;
  /** Subscribe once: call `cb(projectId)` when a `.bib` file of that project changed. */
  onBibChanged?: (cb: (projectId: string) => void) => void;
};

const defaultDeps: RefsDeps = {
  bibEntries: async (pid) => {
    const r = await call(commands.bibEntries(pid));
    return r.ok ? r.data : null;
  },
  documentInfo: async (pid) => {
    const r = await call(commands.engineDocumentInfo(pid));
    return r.ok ? r.data : null;
  },
  compileRev: (pid) => writeSession(pid).compile()?.rev ?? null,
  onBibChanged: (cb) => {
    if (!inTauri) return;
    void events.fsChanged.listen((e) => {
      if (e.payload.paths.some((p) => p.toLowerCase().endsWith(".bib"))) cb(e.payload.project_id);
    });
  },
};

// ── Rows ─────────────────────────────────────────────────────────────────────

/**
 * "Corrigan, Vogel, Costa, et al. · 2024": up to four family names in full ("Corrigan, Vogel,
 * Zhong, Chen · 2023"), otherwise the first three + "et al." (both as in 03A).
 */
export function authorLine(e: Pick<BibEntryDto, "authors" | "year">): string {
  const names = e.authors.length > 4 ? `${e.authors.slice(0, 3).join(", ")}, et al.` : e.authors.join(", ");
  const parts = [names, e.year ?? ""].filter(Boolean);
  return parts.join(" · ") || t("write.group.unknownAuthor");
}

export function referenceRow(e: BibEntryDto): CompletionRow {
  return {
    title: authorLine(e),
    detail: e.title || undefined,
    subtitle: `@${e.key}`,
    thumb: { kind: "paper" },
    apply: `@${e.key}`,
    group: GROUP.references,
  };
}

/** A cross-reference target with what the fuzzy matcher looks at and where it is. */
type Target = { row: CompletionRow; fields: MatchFields; page: number; order: number };

const target = (
  group: string,
  icon: string,
  prefix: string | undefined,
  title: string,
  label: string,
  page: number,
  order: number,
): Target => ({
  row: {
    title: title || label,
    prefix,
    subtitle: `@${label}`,
    thumb: { kind: "icon", name: icon },
    apply: `@${label}`,
    group,
  },
  fields: { primary: [label, title], secondary: [[prefix, title, label].filter(Boolean).join(" ")] },
  page,
  order,
});

const words = (s: string) =>
  s
    .toLowerCase()
    .split(/[^\p{L}\p{N}]+/u)
    .filter(Boolean);

/** How well a label name ("sec:dense-retrieval") fits a heading ("Dense retrieval"). */
function slugSimilarity(label: string, heading: string): number {
  const lw = words(label.includes(":") ? label.slice(label.lastIndexOf(":") + 1) : label);
  const hw = words(heading);
  return lw.filter((w) => hw.some((h) => h === w || (w.length >= 4 && (h.startsWith(w) || w.startsWith(h))))).length;
}

/**
 * `DocumentInfo.headings` carries no label; heading labels come separately
 * (`labels` with kind `heading`, document order). Pair them per page: equal
 * counts zip in order, otherwise each label takes the remaining heading on its
 * page whose text fits the label name best (exported for tests).
 */
export function headingLabels(info: Pick<DocumentInfoDto, "headings" | "labels">): (string | null)[] {
  const out: (string | null)[] = info.headings.map(() => null);
  const byPage = new Map<number, string[]>();
  for (const l of info.labels)
    if (l.kind === "heading" && l.page !== null) byPage.set(l.page, [...(byPage.get(l.page) ?? []), l.name]);
  for (const [page, labels] of byPage) {
    const hs = info.headings.map((h, i) => ({ h, i })).filter(({ h }) => h.page === page);
    if (hs.length === labels.length) {
      hs.forEach(({ i }, k) => (out[i] = labels[k]!));
      continue;
    }
    let after = -1;
    for (const label of labels) {
      const free = hs.filter(({ i }) => i > after && out[i] === null);
      if (!free.length) break;
      let pick = free[0]!;
      let best = 0;
      for (const c of free) {
        const s = slugSimilarity(label, c.h.text);
        if (s > best) [best, pick] = [s, c];
      }
      out[pick.i] = label;
      after = pick.i;
    }
  }
  return out;
}

const FIGURE_GROUP: Record<string, { group: string; icon: string; name: string }> = {
  image: { group: GROUP.figures, icon: "ref-figure", name: "Figure" },
  table: { group: GROUP.tables, icon: "ref-table", name: "Table" },
  raw: { group: GROUP.listings, icon: "ref-listing", name: "Listing" },
};

/** Cross-reference targets of a compiled document, per group (document order). */
export function documentTargets(info: DocumentInfoDto): Map<string, Target[]> {
  const out = new Map<string, Target[]>();
  const push = (t: Target) => out.set(t.row.group!, [...(out.get(t.row.group!) ?? []), t]);
  let order = 0;
  const labels = headingLabels(info);
  info.headings.forEach((h: HeadingDto, i) => {
    const label = labels[i];
    if (!label) return;
    const chapter = h.level <= 1;
    push(
      target(
        chapter ? GROUP.chapters : GROUP.sections,
        chapter ? "ref-chapter" : "ref-section",
        h.number ?? undefined,
        h.text,
        label,
        h.page,
        order++,
      ),
    );
  });
  for (const f of info.figures) {
    if (!f.label) continue;
    const kind = FIGURE_GROUP[f.kind] ?? FIGURE_GROUP.image!;
    const prefix = f.number ? `${kind.name} ${f.number}` : kind.name;
    push(target(kind.group, kind.icon, prefix, f.caption.replace(/\.$/, ""), f.label, f.page, order++));
  }
  for (const l of info.labels) {
    if (l.kind !== "equation") continue;
    const page = l.page ?? 0;
    push(target(GROUP.equations, "ref-equation", "Equation", `page ${page + 1}`, l.name, page, order++));
  }
  return out;
}

/** Page range of the chapter the open file belongs to (for "nearby first"). */
function chapterRange(info: DocumentInfoDto, path: string): [number, number] | null {
  const own = info.headings.filter((h) => h.path === path);
  if (!own.length) return null;
  const start = Math.min(...own.map((h) => h.page));
  const last = Math.max(...own.map((h) => h.page));
  const next = info.headings.find((h) => h.level <= 1 && h.page > last && h.path !== path);
  return [start, next ? Math.max(last, next.page - 1) : last];
}

// ── Provider ─────────────────────────────────────────────────────────────────

/** The typed query when the cursor is in an `@` reference (`null` otherwise). */
export function citeQuery(lineBefore: string): string | null {
  const m = REFS_TRIGGER.exec(lineBefore);
  return m ? m[1]! : null;
}

export function createRefsProvider(deps: RefsDeps = defaultDeps): CompletionProvider {
  const bib = new Map<string, Promise<BibEntryDto[]>>();
  const docs = new Map<string, { rev: number | null; info: Promise<DocumentInfoDto | null> }>();
  deps.onBibChanged?.((pid) => bib.delete(pid));

  const bibFor = (pid: string) => {
    let p = bib.get(pid);
    if (!p) {
      // A failed load is retried on the next request.
      const fail = () => {
        bib.delete(pid);
        return [] as BibEntryDto[];
      };
      p = deps.bibEntries(pid).then((e) => e ?? fail(), fail);
      bib.set(pid, p);
    }
    return p;
  };

  const docFor = (pid: string) => {
    const rev = deps.compileRev(pid);
    const cached = docs.get(pid);
    if (cached && cached.rev === rev) return cached.info;
    const entry = { rev, info: deps.documentInfo(pid).catch(() => null) };
    docs.set(pid, entry);
    void entry.info.then((i) => {
      if (!i && docs.get(pid) === entry) docs.delete(pid);
    });
    return entry.info;
  };

  return {
    id: REFS_PROVIDER_ID,
    priority: REFS_PRIORITY,
    trigger: REFS_TRIGGER,
    hints: REFS_HINTS,
    async complete(req: CompletionRequest): Promise<CompletionResponse | null> {
      // LaTeX `@` is the citation picker (D5); `\ref{` completes via the engine.
      if (req.path.endsWith(".tex")) return null;
      const query = citeQuery(req.lineBefore);
      if (query === null) return null;
      const [entries, info] = await Promise.all([bibFor(req.projectId), docFor(req.projectId)]);
      if (req.signal.aborted) return null;
      return groupedResponse(req, query, entries, info);
    },
  };
}

/** Pure part of the provider (exported for tests). */
export function groupedResponse(
  req: Pick<CompletionRequest, "offset" | "path">,
  query: string,
  entries: readonly BibEntryDto[],
  info: DocumentInfoDto | null,
): CompletionResponse | null {
  const groups: CompletionGroup[] = [];
  const rows: CompletionRow[] = [];
  const limit = (g: string) =>
    query ? (LIMIT_TYPED[g] ?? LIMIT_TYPED_DEFAULT) : (LIMIT_EMPTY[g] ?? 0);
  const add = (label: string, total: number, ranked: CompletionRow[]) => {
    const shown = ranked.slice(0, limit(label));
    if (!shown.length) return;
    groups.push({ label, total });
    rows.push(...shown);
  };

  const refs = rankMatches(entries, query, (e) => ({
    primary: [e.key, e.authors[0]],
    secondary: [e.authors.slice(1).join(", "), e.title],
  }));
  add(GROUP.references, entries.length, refs.map(referenceRow));

  if (info) {
    const targets = documentTargets(info);
    const range = chapterRange(info, req.path);
    const distance = (t: Target) =>
      !range ? 0 : t.page < range[0] ? range[0] - t.page : t.page > range[1] ? t.page - range[1] : 0;
    for (const g of [GROUP.chapters, GROUP.sections, GROUP.figures, GROUP.tables, GROUP.equations, GROUP.listings]) {
      const all = targets.get(g) ?? [];
      const ranked = rankMatches(all, query, (t) => t.fields, (a, b) => distance(a) - distance(b));
      add(g, all.length, ranked.map((t) => t.row));
    }
  }
  if (!rows.length) return null;
  return { from: req.offset - query.length - 1, rows, groups };
}

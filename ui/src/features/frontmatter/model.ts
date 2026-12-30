/**
 * Pure logic of the Document Settings screen (04A): value mapping, document
 * parts order, field ⇄ page markers and overlay geometry, calendar grid.
 * Everything here is unit-tested; components stay thin.
 */
import { t, tn } from "~/i18n";
import type {
  CursorBoxDto,
  DocumentInfoDto,
  FieldValue,
  FormField,
  FrontMatterForm,
  FrontMatterRow,
  FrontMatterUpdate,
  MarkerDto,
  PageInfo,
  PartPlacement,
  PartSide,
  Typography,
} from "~/ipc/client";
import { GAP_PAGE, type PreviewOverlay } from "~/features/preview/api";

// ── Field values ─────────────────────────────────────────────────────────────

/** Editable text of a value (`""` for `auto`/`none`). */
export function valueText(v: FieldValue): string {
  switch (v.kind) {
    case "text":
    case "date":
      return v.value;
    case "image":
      return v.path;
    case "raw":
      return v.source;
    default:
      return "";
  }
}

/** The value to write for a text-like field (`email` and `select` are text too). */
export function textValue(field: FormField, text: string): FieldValue {
  if (field.kind === "date") return text ? { kind: "date", value: text } : field.optional ? { kind: "none" } : { kind: "date", value: text };
  if (!text && field.optional) return { kind: "none" };
  return { kind: "text", value: text };
}

/** Same value? (`text` vs `none` with an empty string are equal for display.) */
export function sameValue(a: FieldValue, b: FieldValue): boolean {
  return a.kind === b.kind && valueText(a) === valueText(b);
}

const LONG_DATE = new Intl.DateTimeFormat("en-GB", { day: "numeric", month: "long", year: "numeric", timeZone: "UTC" });

/** `2027-02-14` → "14 February 2027" (invalid input is returned unchanged). */
export function formatDate(iso: string): string {
  const d = parseIsoDate(iso);
  return d ? LONG_DATE.format(d) : iso;
}

export function parseIsoDate(iso: string): Date | null {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(iso);
  if (!m) return null;
  const d = new Date(Date.UTC(+m[1]!, +m[2]! - 1, +m[3]!));
  return d.getUTCMonth() === +m[2]! - 1 ? d : null;
}

export function toIsoDate(year: number, month: number, day: number): string {
  return `${String(year).padStart(4, "0")}-${String(month + 1).padStart(2, "0")}-${String(day).padStart(2, "0")}`;
}

/** Local calendar day of a Date (not UTC: shortly after midnight in Germany this is already "today"). */
export function toLocalIsoDate(date: Date): string {
  return toIsoDate(date.getFullYear(), date.getMonth(), date.getDate());
}

/** Last path segment ("figures/uni-ms-logo.svg" → "uni-ms-logo.svg"). */
export function fileName(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
}

// ── Typography ───────────────────────────────────────────────────────────────

export function sizeLabel(size: number | null): string {
  if (size == null) return "";
  return `${Number.isInteger(size) ? size : size.toFixed(1)} pt`;
}

/** "Libertinus Serif, 11 pt" */
export function fontLabel(t: Pick<Typography, "body_font" | "body_size">): string {
  return t.body_size == null ? t.body_font : `${t.body_font}, ${sizeLabel(t.body_size)}`;
}

export function citationLabel(t: Pick<Typography, "citation_style" | "citation_styles">): string {
  return t.citation_styles.find((c) => c.id === t.citation_style)?.label ?? t.citation_style;
}

// ── Front matter ─────────────────────────────────────────────────────────────

/** "EN + DE" */
export function languagesLabel(selected: readonly string[]): string {
  return selected.map((l) => l.toUpperCase()).join(" + ");
}

/** Menu choices for the Abstract language menu: each language alone, then all together. */
export function languageChoices(options: readonly string[]): string[][] {
  const singles = options.map((o) => [o]);
  return options.length > 1 ? [...singles, [...options]] : singles;
}

export function toUpdates(rows: readonly FrontMatterRow[]): FrontMatterUpdate[] {
  return rows.map((r) => ({
    key: r.key,
    side: r.side,
    enabled: r.enabled,
    languages: r.languages ? [...r.languages.selected] : null,
    depth: r.depth ? r.depth.value : null,
  }));
}

// ── Document parts (Issue 2b §B9) ────────────────────────────────────────────

type PartLike = Pick<FrontMatterRow, "key" | "movable" | "side" | "placement">;

/** Whether a part with `placement` may sit on `side` of the main text. */
export function allowsSide(placement: PartPlacement, side: PartSide): boolean {
  return placement === "either" || placement === side;
}

/**
 * A drop position for a movable part: before the `index`-th *other* movable
 * part on `side`, or after that side's last part when `index` equals their
 * count. Fixed parts never move (they lead their side, as the templates render them).
 */
export type PartTarget = { side: PartSide; index: number };

const SIDES: readonly PartSide[] = ["before", "after"];

export const sameTarget = (a: PartTarget, b: PartTarget) => a.side === b.side && a.index === b.index;

const otherMovables = <T extends PartLike>(rows: readonly T[], key: string, side: PartSide) =>
  rows.filter((r) => r.side === side && r.movable && r.key !== key);

/** Every position `key` may be dropped at, in reading order (its own position included). */
export function partTargets(rows: readonly PartLike[], key: string): PartTarget[] {
  const row = rows.find((r) => r.key === key);
  if (!row?.movable) return [];
  const out: PartTarget[] = [];
  for (const side of SIDES) {
    if (!allowsSide(row.placement, side)) continue;
    const n = otherMovables(rows, key, side).length;
    for (let index = 0; index <= n; index++) out.push({ side, index });
  }
  return out;
}

/** Where `key` is now (a target equal to this is "back home"). */
export function currentTarget(rows: readonly PartLike[], key: string): PartTarget | null {
  const at = rows.findIndex((r) => r.key === key);
  if (at < 0) return null;
  const side = rows[at]!.side;
  const index = rows.slice(0, at).filter((r) => r.side === side && r.movable).length;
  return { side, index };
}

/** Rows in reading order (every `before` part, then every `after` part) with `key` moved to `target`. */
export function movePart<T extends PartLike>(rows: readonly T[], key: string, target: PartTarget): T[] {
  const row = rows.find((r) => r.key === key);
  if (!row?.movable || !allowsSide(row.placement, target.side)) return [...rows];
  const rest = rows.filter((r) => r.key !== key);
  const movables = otherMovables(rest, key, target.side);
  let at: number;
  if (target.index < movables.length) at = rest.indexOf(movables[Math.max(0, target.index)]!);
  else {
    let last = -1;
    rest.forEach((r, i) => r.side === target.side && (last = i));
    at = last >= 0 ? last + 1 : target.side === "before" ? 0 : rest.length;
  }
  rest.splice(at, 0, { ...row, side: target.side });
  return [...rest.filter((r) => r.side === "before"), ...rest.filter((r) => r.side === "after")];
}

/** The neighbor position for ⌥↑ (`-1`) / ⌥↓ (`+1`), crossing the main text; `null` at the ends. */
export function stepTarget(rows: readonly PartLike[], key: string, dir: -1 | 1): PartTarget | null {
  const targets = partTargets(rows, key);
  const cur = currentTarget(rows, key);
  const i = cur ? targets.findIndex((t) => sameTarget(t, cur)) : -1;
  return i < 0 ? null : (targets[i + dir] ?? null);
}

/** Block ids of the Document Parts list in DOM order: eyebrow, before rows, main text, eyebrow, after rows. */
export const BEFORE_EYEBROW = "@before";
export const MAIN_TEXT = "@main";
export const AFTER_EYEBROW = "@after";
export function partBlocks(rows: readonly Pick<FrontMatterRow, "key" | "side">[]): string[] {
  return [
    BEFORE_EYEBROW,
    ...rows.filter((r) => r.side === "before").map((r) => r.key),
    MAIN_TEXT,
    AFTER_EYEBROW,
    ...rows.filter((r) => r.side === "after").map((r) => r.key),
  ];
}

/** Index into `blocks` without `key` before which `key` lands for `target`. */
export function insertionIndex(blocks: readonly string[], rows: readonly PartLike[], key: string, target: PartTarget): number {
  const rest = blocks.filter((b) => b !== key);
  const movables = otherMovables(rows, key, target.side);
  if (target.index < movables.length) return rest.indexOf(movables[target.index]!.key);
  if (target.side === "before") return rest.indexOf(MAIN_TEXT);
  return rest.length;
}

export type BlockBox = { top: number; height: number };

/**
 * Drag layout: the dragged block (`from`) leaves the flow and is inserted
 * before remaining block `insertAt`. Returns every block's offset from its
 * layout position (blocks after the origin close the gap, blocks from the
 * insertion point on open one) and, for `from`, the offset to its landing spot.
 */
export function dropOffsets(blocks: readonly BlockBox[], from: number, insertAt: number): number[] {
  const h = blocks[from]!.height;
  const rest = blocks.map((_, i) => i).filter((i) => i !== from);
  const closed = (i: number) => (i > from ? -h : 0);
  const out = blocks.map((_, i) => (i === from ? 0 : closed(i) + (rest.indexOf(i) >= insertAt ? h : 0)));
  const prev = rest[insertAt - 1];
  const landing = prev === undefined ? blocks[0]!.top : blocks[prev]!.top + blocks[prev]!.height + closed(prev);
  out[from] = landing - blocks[from]!.top;
  return out;
}

/** "Main text · 6 chapters" */
export function chaptersLabel(n: number): string {
  return tn("frontmatter.chapters", n);
}

type PageRanges = Pick<DocumentInfoDto, "page_count" | "front_matter_pages" | "back_matter_page">;

/** "pp. 1–47": the main text's own page numbers (it restarts at 1 after the parts before it). */
export function mainTextPagesLabel(info: PageRanges | null): string {
  if (!info || info.page_count === 0) return "";
  const n = (info.back_matter_page ?? info.page_count) - info.front_matter_pages;
  if (n <= 0) return "";
  return n === 1 ? t("frontmatter.pageRangeOne") : t("frontmatter.pageRange", { page: n });
}

// ── Preview ⇄ fields ─────────────────────────────────────────────────────────

/** The field whose value range in `template.typ` contains `offset` (narrowest wins). */
export function fieldAtOffset(fields: readonly FormField[], offset: number): FormField | undefined {
  let best: FormField | undefined;
  for (const f of fields) {
    if (f.from == null || f.to == null) continue;
    if (offset < f.from || offset > f.to) continue;
    if (!best || f.to - f.from < best.to! - best.from!) best = f;
  }
  return best;
}

/** Where to ask the engine for a field's rendered position: just inside the value (past a string's quote). */
export function focusOffset(field: Pick<FormField, "from" | "to">): number | null {
  if (field.from == null) return null;
  if (field.to == null) return field.from;
  return Math.min(field.from + 1, field.to);
}

/**
 * Accent outline box + label pill for a focused field, from the engine's
 * cursor boxes (block left edge + vertical extent). Boxes don't carry a width,
 * so the box is centered on the page (title pages are centered; for
 * left-aligned blocks this is the text block width). One overlay per page.
 */
export function overlaysFromBoxes(boxes: readonly CursorBoxDto[], pages: readonly PageInfo[], label: string, pad = 6): PreviewOverlay[] {
  const byPage = new Map<number, { x: number; top: number; bottom: number }>();
  for (const b of boxes) {
    if (b.x_pt == null || b.top_pt == null || b.bottom_pt == null) continue;
    const cur = byPage.get(b.page);
    byPage.set(
      b.page,
      cur
        ? { x: Math.min(cur.x, b.x_pt), top: Math.min(cur.top, b.top_pt), bottom: Math.max(cur.bottom, b.bottom_pt) }
        : { x: b.x_pt, top: b.top_pt, bottom: b.bottom_pt },
    );
  }
  const out: PreviewOverlay[] = [];
  for (const [page, g] of byPage) {
    const w = pages[page]?.width_pt;
    const width = w && w - 2 * g.x > 24 ? w - 2 * g.x : 240;
    out.push({
      page,
      x_pt: g.x - pad,
      y_pt: g.top - pad,
      width_pt: width + 2 * pad,
      height_pt: g.bottom - g.top + 2 * pad,
      label,
    });
  }
  return out.sort((a, b) => a.page - b.page);
}

/**
 * Pages shown in the 2-up spread: the parts before the main text (title page
 * included; two pages when the template has no front-matter label), one empty
 * page standing for the main text ([`GAP_PAGE`]) and the parts after it, so every
 * part's page can be clicked. A LaTeX file without our labels has part markers
 * instead: the title page and each part's first page.
 */
export function spreadPages(
  all: readonly PageInfo[],
  info: Pick<DocumentInfoDto, "front_matter_pages" | "back_matter_page" | "markers"> | null,
): number[] {
  const back = info?.back_matter_page;
  const parts = (info?.markers ?? []).filter((m) => m.kind === "part" && (back == null || m.page < back));
  const front =
    info && info.front_matter_pages > 0 ? info.front_matter_pages : parts.length ? Math.max(...parts.map((m) => m.page)) + 1 : 2;
  const out = Array.from({ length: Math.min(all.length, front) }, (_, i) => i);
  if (front < Math.min(back ?? all.length, all.length)) out.push(GAP_PAGE);
  if (back != null) for (let p = Math.max(back, front); p < all.length; p++) out.push(p);
  return out;
}

// ── Field ⇄ page markers (Issue 2b §B7/§B8) ──────────────────────────────────

/** A marker box with its numbers present (`f64`s cross IPC as `number | null`). */
type Box = { page: number; x: number; y: number; w: number; h: number };
const boxOf = (m: MarkerDto): Box | null =>
  m.x_pt == null || m.y_pt == null || m.width_pt == null || m.height_pt == null
    ? null
    : { page: m.page, x: m.x_pt, y: m.y_pt, w: m.width_pt, h: m.height_pt };

/** The template's `<tw-field:KEY>` boxes for one field (a field rendered twice has two). */
export function fieldMarkers(markers: readonly MarkerDto[], key: string): Box[] {
  return markers.flatMap((m) => (m.kind === "field" && m.key === key ? (boxOf(m) ?? []) : []));
}

/** Accent outline + label pill around each rendered place of a field (padded by `pad` pt). */
export function overlaysFromMarkers(markers: readonly MarkerDto[], key: string, label: string, pad = 6): PreviewOverlay[] {
  return fieldMarkers(markers, key).map((b) => ({
    page: b.page,
    x_pt: b.x - pad,
    y_pt: b.y - pad,
    width_pt: b.w + 2 * pad,
    height_pt: b.h + 2 * pad,
    label,
  }));
}

/** The field whose marker box contains the point (`slop` pt around it); the smallest box wins. */
export function fieldAtPoint(markers: readonly MarkerDto[], hit: { page: number; x_pt: number; y_pt: number }, slop = 2): string | undefined {
  let best: { key: string; area: number } | undefined;
  for (const m of markers) {
    const b = m.kind === "field" && m.page === hit.page ? boxOf(m) : null;
    if (!b) continue;
    const inside = hit.x_pt >= b.x - slop && hit.x_pt <= b.x + b.w + slop && hit.y_pt >= b.y - slop && hit.y_pt <= b.y + b.h + slop;
    if (inside && (!best || b.w * b.h < best.area)) best = { key: m.key, area: b.w * b.h };
  }
  return best?.key;
}

/**
 * The toggleable parts a page belongs to, in marker order: a part starts on the
 * page of its `<tw-part:KEY>` marker and runs until the next part, the main text
 * (`front_matter_pages`), the back matter (`back_matter_page`) or the end. Parts
 * starting on one page share it. Without a front-matter label a part before the
 * main text covers its first page.
 */
export function partsAtPage(
  markers: readonly MarkerDto[],
  page: number,
  info: Pick<DocumentInfoDto, "page_count" | "front_matter_pages" | "back_matter_page">,
): string[] {
  const starts = markers.filter((m) => m.kind === "part").sort((a, b) => a.page - b.page);
  const back = info.back_matter_page ?? info.page_count;
  const bounds = [...starts.map((m) => m.page), info.front_matter_pages, back, info.page_count].filter((b) => b > 0);
  const out: string[] = [];
  for (const m of starts) {
    if (m.page > page) break;
    const own = info.front_matter_pages === 0 && m.page < back ? [m.page + 1] : [];
    const end = Math.min(...bounds.filter((b) => b > m.page), ...own);
    if (page < end && !out.includes(m.key)) out.push(m.key);
  }
  return out;
}

/** Outline of a whole page with a label pill (the page a click found, 04A); several parts share one pill. */
export function pageOverlay(page: number, pages: readonly PageInfo[], label: string): PreviewOverlay[] {
  const p = pages[page];
  if (!p?.width_pt || !p.height_pt) return [];
  return [{ page, x_pt: 0, y_pt: 0, width_pt: p.width_pt, height_pt: p.height_pt, label, kind: "page" }];
}

// ── Calendar ─────────────────────────────────────────────────────────────────

export type CalendarDay = { year: number; month: number; day: number; inMonth: boolean; iso: string };

/** 6×7 grid for `month` (0-based), weeks starting Monday (European convention). */
export function monthGrid(year: number, month: number): CalendarDay[] {
  const first = new Date(Date.UTC(year, month, 1));
  const lead = (first.getUTCDay() + 6) % 7; // Monday = 0
  return Array.from({ length: 42 }, (_, i) => {
    const d = new Date(Date.UTC(year, month, 1 - lead + i));
    const y = d.getUTCFullYear();
    const m = d.getUTCMonth();
    const day = d.getUTCDate();
    return { year: y, month: m, day, inMonth: m === month, iso: toIsoDate(y, m, day) };
  });
}

// ── Form patches (optimistic state) ──────────────────────────────────────────

export function withFieldValue(form: FrontMatterForm, key: string, value: FieldValue): FrontMatterForm {
  return { ...form, fields: form.fields.map((f) => (f.key === key ? { ...f, value } : f)) };
}

export function withRows(form: FrontMatterForm, rows: FrontMatterRow[]): FrontMatterForm {
  return { ...form, front_matter: rows };
}

export function withTypography(form: FrontMatterForm, t: Partial<Pick<Typography, "body_font" | "body_size" | "citation_style">>): FrontMatterForm {
  return { ...form, typography: { ...form.typography, ...t } };
}

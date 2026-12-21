/**
 * DOM for the 03A completion popover rows (CodeMirror renders the list; we
 * render each option's content and append the footer). Values from Paper
 * `IN6-0` › "Cite Autocomplete"; styles live in `theme.ts`.
 */
import { t } from "~/i18n";
import { createRoot } from "solid-js";
import { iconByName } from "~/design/icons";
import type { CompletionRow } from "../../seams";

/** Leading 22 px slot: mini page (`paper`) or a kind badge / icon. */
export function renderThumb(thumb: CompletionRow["thumb"]): HTMLElement {
  const slot = el("div", "tw-c-thumb");
  if (!thumb) return slot;
  if (thumb.kind === "paper") {
    const page = el("div", "tw-c-page");
    page.append(
      el("div", "tw-c-page-title"),
      el("div", "tw-c-page-line"),
      el("div", thumb.highlighted ? "tw-c-page-hl" : "tw-c-page-line"),
      el("div", "tw-c-page-line"),
    );
    slot.append(page);
    return slot;
  }
  const name = thumb.name;
  const refIcon = REF_ICONS[name];
  if (refIcon) {
    const wrap = el("div", "tw-c-icon tw-c-ref-icon");
    wrap.innerHTML = `<svg width="14" height="14" viewBox="0 0 14 14" fill="none" stroke="currentColor" stroke-width="1.1" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${refIcon}</svg>`;
    slot.append(wrap);
    return slot;
  }
  if (name.startsWith("typst-")) {
    slot.append(kindBadge(name.slice(6)));
    return slot;
  }
  const Icon = iconByName(name);
  if (Icon) {
    const node = createRoot(() => Icon({ size: 14 }) as unknown as Node);
    const wrap = el("div", "tw-c-icon");
    wrap.append(node);
    slot.append(wrap);
  }
  return slot;
}

/**
 * Kind icons of the grouped `@` popover (Paper 03A › "Cite Autocomplete
 * (grouped)"), 14×14 strokes; equation and listing follow the same style.
 */
const REF_ICONS: Record<string, string> = {
  "ref-chapter": `<rect x="2.5" y="1.5" width="9" height="11" rx="1.5"/><path d="M4.5 4.5h5M4.5 7h5M4.5 9.5h3"/>`,
  "ref-section": `<path d="M5.5 2L4.5 12M9.5 2L8.5 12M2.5 5h9.5M2 9h9.5"/>`,
  "ref-figure": `<rect x="1.75" y="2.5" width="10.5" height="9" rx="1.5"/><path d="M2.5 10.5l3-3 2.25 2.25L9.25 8.25l2.25 2.25"/><circle cx="9.25" cy="5.25" r="0.9" fill="currentColor" stroke="none"/>`,
  "ref-table": `<rect x="1.75" y="2.5" width="10.5" height="9" rx="1.5"/><path d="M1.75 5.5h10.5M1.75 8.5h10.5M5.5 5.5v6" stroke-linecap="butt"/>`,
  "ref-equation": `<path d="M10.5 3H3.5l3.5 4-3.5 4h7"/>`,
  "ref-listing": `<rect x="1.75" y="2.5" width="10.5" height="9" rx="1.5"/><path d="M4.5 6l-1.25 1L4.5 8M9.5 6l1.25 1L9.5 8M7.75 5.5l-1.5 3"/>`,
};

const KIND_GLYPH: Record<string, string> = {
  func: "ƒ",
  type: "T",
  param: "p",
  constant: "c",
  path: "/",
  package: "⧉",
  label: "<>",
  font: "Aa",
  syntax: "#",
  symbol: "Ω",
};

/** `func` · `param` · `symbol:→` … → small mono badge colored like the syntax highlighter. */
export function kindBadge(kind: string): HTMLElement {
  const [base, glyph] = splitOnce(kind, ":");
  const badge = el("div", `tw-c-kind tw-c-kind-${base}`);
  badge.textContent = glyph || KIND_GLYPH[base] || "·";
  badge.setAttribute("aria-hidden", "true");
  return badge;
}

function splitOnce(s: string, sep: string): [string, string] {
  const i = s.indexOf(sep);
  return i < 0 ? [s, ""] : [s.slice(0, i), s.slice(i + sep.length)];
}

/**
 * Grouped rows with an icon thumb (Chapters, Sections, Figures…) render on one
 * line: icon · prefix + title · `@label` right-aligned (03A, 28 px rows).
 */
export function isLineRow(row: CompletionRow): boolean {
  return row.group !== undefined && row.thumb?.kind === "icon" && !row.detail && !row.meta;
}

export function renderRow(row: CompletionRow): HTMLElement {
  if (isLineRow(row)) return renderLineRow(row);
  const wrap = el("div", "tw-c-row");
  const text = el("div", "tw-c-text");
  const title = el("div", "tw-c-title");
  title.textContent = row.title;
  text.append(title);
  if (row.detail) {
    const detail = el("div", "tw-c-detail");
    detail.textContent = row.detail;
    text.append(detail);
  }
  // 03I library card: title · "Corrigan et al. · ICLR 2024 · 12 highlights" (12/16) · @key.
  const libraryCard = !!row.group && row.thumb?.kind === "paper" && !!row.meta && !row.detail;
  if (libraryCard) {
    const meta = el("div", "tw-c-detail tw-c-lib-meta");
    meta.textContent = row.meta!;
    text.append(meta);
  }
  if (row.subtitle) {
    const sub = el("div", "tw-c-subtitle");
    sub.textContent = row.subtitle;
    text.append(sub);
  }
  if (row.meta && !libraryCard) {
    const meta = el("div", "tw-c-meta");
    meta.textContent = row.meta;
    text.append(meta);
  }
  wrap.append(renderThumb(row.thumb), text);
  return wrap;
}

function renderLineRow(row: CompletionRow): HTMLElement {
  const wrap = el("div", "tw-c-row tw-c-row-line");
  const title = el("div", "tw-c-line-title");
  if (row.prefix) {
    const prefix = el("span", "tw-c-prefix");
    prefix.textContent = row.prefix;
    title.append(prefix, "  ");
  }
  title.append(row.title);
  wrap.append(renderThumb(row.thumb), title);
  if (row.subtitle) {
    const sub = el("div", "tw-c-line-label");
    sub.textContent = row.subtitle;
    wrap.append(sub);
  }
  return wrap;
}

/**
 * Eyebrow header before the first row of a group ("REFERENCES"). Not an option:
 * CodeMirror's ↑↓ skip it; a click on it neither applies nor blurs the editor.
 */
const GROUP_KEYS = {
  References: "write.group.references",
  Chapters: "write.group.chapters",
  Sections: "write.group.sections",
  Figures: "write.group.figures",
  Tables: "write.group.tables",
  Equations: "write.group.equations",
  Listings: "write.group.listings",
  "From your Library": "write.group.library",
} as const;

/** Localized group header ("References", "From your Library"). */
export function groupLabel(label: string): string {
  const key = (GROUP_KEYS as Record<string, string>)[label];
  return key ? t(key as Parameters<typeof t>[0]) : label;
}

export function renderGroupHeader(label: string): HTMLElement {
  const header = el("completion-section", "tw-c-group");
  header.setAttribute("role", "presentation");
  header.textContent = groupLabel(label);
  header.addEventListener("mousedown", (e) => {
    e.preventDefault();
    e.stopPropagation();
  });
  return header;
}

export function renderFooter(source: string | undefined, hints: string | undefined): HTMLElement {
  const footer = el("div", "tw-c-footer");
  const left = el("div", "tw-c-source");
  left.textContent = source ?? "";
  const right = el("div", "tw-c-hints");
  right.textContent = hints ?? "";
  footer.append(left, right);
  return footer;
}

function el(tag: string, cls: string): HTMLElement {
  const e = document.createElement(tag);
  e.className = cls;
  return e;
}

/**
 * Pure logic of the citation style picker (Issue 11 §7): which styles an engine
 * offers, their groups and order, row examples, plain words, the footer change
 * line and plain-language `.csl` errors.
 */
import { t } from "~/i18n";
import type { AppError, CitationKind, CitationStyle, EngineKind, PageWording } from "~/ipc/client";
import {
  exampleText,
  examplesFor,
  pageExample,
  rowExample,
  type ExampleEngine,
  type ExamplePart,
  type PageExamples,
} from "./examples";

/** Internal id of the "Template default" row in Settings › New projects. */
export const TEMPLATE_DEFAULT = "__template_default__";

export type OwnStyleFile = { id: string; name: string; path?: string; kind?: CitationKind };

export type PickerRowData = {
  id: string;
  name: string;
  kind: CitationKind;
  example: ExamplePart[];
  page: PageExamples | undefined;
  /** File name of an own style (shown under its row). */
  ownFile?: string;
  checked: boolean;
  disabled: boolean;
  /** The template locks this row (grey filled radio + badge). */
  lockedCurrent: boolean;
  plain: string;
  badge?: { tone: "hint" | "default" | "template"; text: string };
  aria: string;
};

export type PickerGroupData = { key: string; title: string; rows: PickerRowData[] };

type GroupKey = "own" | "names" | "numbers" | "footnotes";

/** Display order from the approved boards (18A / 18B). */
const DISPLAY_ORDER: Record<string, number> = {
  apa: 10,
  "harvard-cite-them-right": 15,
  "chicago-author-date": 20,
  mla: 25,
  authoryear: 28,
  ieee: 30,
  numeric: 35,
  alphabetic: 38,
  "chicago-notes": 40,
};

export function engineOf(engine: EngineKind): ExampleEngine {
  return engine === "latex" ? "latex" : "typst";
}

/** The styles an engine can print: Typst uses `typst_name`, LaTeX `biblatex`. */
export function stylesForEngine(styles: readonly CitationStyle[], engine: EngineKind): CitationStyle[] {
  return engine === "latex" ? styles.filter((s) => s.biblatex != null) : styles.filter((s) => s.typst_name != null);
}

export function groupOf(kind: CitationKind): Exclude<GroupKey, "own"> {
  switch (kind) {
    case "numeric":
    case "label":
      return "numbers";
    case "notes":
      return "footnotes";
    default:
      return "names";
  }
}

export function groupTitle(key: GroupKey): string {
  switch (key) {
    case "own":
      return t("citations.picker.group.own");
    case "numbers":
      return t("citations.picker.group.numbers");
    case "footnotes":
      return t("citations.picker.group.footnotes");
    default:
      return t("citations.picker.group.names");
  }
}

/** Plain words of a style kind (§7 table). */
export function plainWords(kind: CitationKind): string {
  switch (kind) {
    case "author-date":
      return t("citations.picker.plain.authorDate");
    case "author-page":
      return t("citations.picker.plain.authorPage");
    case "numeric":
      return t("citations.picker.plain.numeric");
    case "label":
      return t("citations.picker.plain.label");
    case "notes":
      return t("citations.picker.plain.notes");
  }
}

/** Short name used in footer and toast copy ("APA 7th" → "APA", "Chicago notes" → "Chicago"). */
export function shortStyleName(name: string): string {
  const trimmed = name.trim();
  const stripped = trimmed.replace(/\s+(?:\d+(?:st|nd|rd|th)?)$/i, "").trim();
  if (/^chicago\b/i.test(stripped)) return "Chicago";
  return stripped || trimmed;
}

/** Toast/footer labels: full names when the short names would collide (Chicago author-date ↔ Chicago notes). */
export function changeLabels(oldName: string | undefined, newName: string): { oldLabel: string; newLabel: string } {
  const oldShort = oldName ? shortStyleName(oldName) : shortStyleName(newName);
  const newShort = shortStyleName(newName);
  if (oldName && oldShort === newShort) return { oldLabel: oldName, newLabel: newName };
  return { oldLabel: oldShort, newLabel: newShort };
}

/** Package progress words ("1.2 of 3.4 MB"), through the catalog. */
export function mbLabel(done: number, total: number | null): string {
  const d = (done / 1048576).toFixed(1);
  if (total == null) return t("citations.picker.mbDone", { done: d });
  return t("citations.picker.mbProgress", { done: d, total: (total / 1048576).toFixed(1) });
}

/** Category label for the soft field hint (C9). Unknown styles get no hint. */
export function hintLabel(styleId: string): string | null {
  switch (styleId) {
    case "ieee":
      return t("citations.picker.hint.computer");
    case "apa":
      return t("citations.picker.hint.psychology");
    case "mla":
      return t("citations.picker.hint.languages");
    case "chicago-notes":
      return t("citations.picker.hint.history");
    default:
      return null;
  }
}

/** Build the groups and rows shown in the left half of the picker. */
export function buildGroups(opts: {
  engine: EngineKind;
  styles: readonly CitationStyle[];
  current: string | null;
  currentStyle?: { id: string; name: string; kind: CitationKind } | null;
  templateDefault?: string | null;
  locked?: boolean;
  hintStyle?: string | null;
  ownFiles?: readonly OwnStyleFile[];
  mode?: "document" | "default" | "new-project";
}): PickerGroupData[] {
  const engine = engineOf(opts.engine);
  const mode = opts.mode ?? "document";
  const locked = !!opts.locked;
  const ownFiles = opts.ownFiles ?? [];
  const available = stylesForEngine(opts.styles, opts.engine);
  const knownIds = new Set([...available.map((s) => s.id), ...ownFiles.map((f) => f.id)]);
  const current = opts.current && opts.current.length ? opts.current : null;
  const currentIsKnown = current != null && knownIds.has(current);
  const showDefaultBadge = current == null || !currentIsKnown;

  const row = (
    s: { id: string; name: string; kind: CitationKind },
    extra: Partial<PickerRowData> = {},
  ): PickerRowData => {
    const ex = examplesFor(engine, s.id);
    const example = extra.example ?? ex?.row ?? rowExample(engine, s.id);
    const page = extra.page ?? pageExample(engine, s.id);
    const plain = plainWords(s.kind);
    const checked = extra.checked ?? current === s.id;
    const disabled = locked;
    const lockedCurrent = locked && current === s.id;
    const hintText = opts.hintStyle === s.id ? hintLabel(s.id) : null;
    const badge: PickerRowData["badge"] = lockedCurrent
      ? { tone: "template", text: t("citations.picker.templateBadge") }
      : hintText
        ? { tone: "hint", text: t("citations.picker.hint", { field: hintText }) }
        : !locked && showDefaultBadge && opts.templateDefault === s.id && extra.ownFile == null
          ? { tone: "default", text: t("citations.picker.templateDefaultBadge") }
          : undefined;
    const exText = exampleText(example);
    const aria = [`${s.name}. ${plain}`, exText, badge?.text].filter((x): x is string => !!x).join(" ");
    return {
      id: s.id,
      name: s.name,
      kind: s.kind,
      example,
      page,
      ownFile: extra.ownFile,
      checked,
      disabled,
      lockedCurrent,
      plain,
      badge,
      aria,
      ...extra,
    };
  };

  const groups: PickerGroupData[] = [];

  if (mode === "default") {
    const defaultChecked = current == null || current === "";
    groups.push({
      key: "default",
      title: t("citations.picker.group.default"),
      rows: [
        {
          id: TEMPLATE_DEFAULT,
          name: t("citations.picker.templateDefault"),
          kind: "author-date",
          example: [],
          page: undefined,
          checked: defaultChecked,
          disabled: false,
          lockedCurrent: false,
          plain: t("citations.picker.defaultHint"),
          aria: `${t("citations.picker.templateDefault")}. ${t("citations.picker.defaultHint")}`,
        },
      ],
    });
  }

  const ownRows: PickerRowData[] = [];
  for (const f of ownFiles) {
    ownRows.push(row({ id: f.id, name: f.name, kind: f.kind ?? "author-date" }, { ownFile: f.path ?? f.name }));
  }
  // A current own style that is not in the listed files still appears.
  if (current && !knownIds.has(current) && current.endsWith(".csl")) {
    const name = opts.currentStyle?.name ?? current.split("/").pop()?.replace(/\.csl$/i, "") ?? current;
    const kind = opts.currentStyle?.kind ?? "author-date";
    ownRows.push(row({ id: current, name, kind }, { ownFile: current, checked: true }));
  }
  if (ownRows.length) {
    groups.push({ key: "own", title: groupTitle("own"), rows: ownRows });
  }

  const byGroup: Record<Exclude<GroupKey, "own">, PickerRowData[]> = { names: [], numbers: [], footnotes: [] };
  for (const s of available) byGroup[groupOf(s.kind)].push(row(s));

  // A template-locked style outside the list (ACL) sits on top of its fitting group.
  if (locked && current && !knownIds.has(current)) {
    const s = opts.currentStyle ?? { id: current, name: current, kind: "author-date" as CitationKind };
    byGroup[groupOf(s.kind)].unshift(row(s, { checked: true }));
  } else if (current && !knownIds.has(current) && !current.endsWith(".csl")) {
    // An imported project's unknown style: show it as a row so it can be kept.
    const s = opts.currentStyle ?? { id: current, name: current, kind: "author-date" as CitationKind };
    byGroup[groupOf(s.kind)].unshift(row(s, { checked: true }));
  }

  const sortRows = (rows: PickerRowData[]) =>
    rows
      .map((r, i) => ({ r, i, order: DISPLAY_ORDER[r.id] ?? 5 }))
      .sort((a, b) => a.order - b.order || a.i - b.i)
      .map((x) => x.r);

  for (const key of ["names", "numbers", "footnotes"] as const) {
    const rows = sortRows(byGroup[key]);
    if (rows.length) groups.push({ key, title: groupTitle(key), rows });
  }
  return groups;
}

/** Footer change line for choosing `next` in place of `current` (§7). */
export function changeWording(
  current: CitationStyle | undefined,
  next: CitationStyle,
  engine: EngineKind,
): { lead: string; detail: string } {
  if (current && current.id === next.id) {
    return {
      lead: t("citations.picker.currentStyle", { name: next.name }),
      detail: t("citations.picker.currentHint"),
    };
  }
  const name = changeLabels(current?.name, next.name).newLabel;
  const oldKind = current?.kind;
  let change: string;
  if (next.kind === "numeric") change = t("citations.picker.changeNumeric");
  else if (next.kind === "notes") change = t("citations.picker.changeNotes");
  else if (oldKind && groupOf(oldKind) !== groupOf(next.kind) && groupOf(oldKind) === "numbers") {
    change = t("citations.picker.changeNames");
  } else {
    change = t("citations.picker.changeList", { name });
  }
  const wording = (style: CitationStyle | undefined): PageWording =>
    style?.page_wording ?? (engine === "latex" ? "bare" : "labelled");
  const oldWording = wording(current);
  const pagesChange = engine === "typst" && oldWording !== next.page_wording;
  const packageNeeded =
    engine === "latex" && !!next.biblatex?.package && next.biblatex.package !== current?.biblatex?.package;
  const detail = packageNeeded
    ? t("citations.picker.packageFirst")
    : pagesChange
      ? t("citations.picker.pagesAdjusted")
      : t("citations.picker.pagesStay");
  return { lead: t("citations.picker.chooseLine", { name, change }), detail };
}

export type CslError = { title: string; body: string };

/** Stable `detail` codes emitted by Rust for `.csl` files and package installs. */
export const CSL_CODE = {
  notStyle: "csl:not-style",
  dependent: "csl:dependent",
  noLayout: "csl:no-layout",
  tooBig: "csl:too-big",
  badName: "csl:bad-name",
  exists: "csl:exists",
  unreadable: "csl:unreadable",
  notCslFile: "csl:not-csl-file",
  typstOnly: "csl:typst-only",
  offline: "csl:offline",
  ownTex: "csl:own-tex",
  installFailed: "csl:install-failed",
} as const;

/** Plain-language card for a bad `.csl` file; words come from the Rust error code, never the message. */
export function cslError(error: AppError, fileName: string): CslError {
  const title = t("citations.picker.fileErrorTitle");
  let body: string;
  switch (error.detail) {
    case CSL_CODE.dependent:
      body = t("citations.picker.fileErrorDependent", { name: fileName });
      break;
    case CSL_CODE.notStyle:
      body = t("citations.picker.fileErrorNotCsl");
      break;
    case CSL_CODE.noLayout:
      body = t("citations.picker.fileErrorNoLayout");
      break;
    case CSL_CODE.tooBig:
      body = t("citations.picker.fileErrorTooBig");
      break;
    case CSL_CODE.badName:
      body = t("citations.picker.fileErrorBadName");
      break;
    case CSL_CODE.exists:
      body = t("citations.picker.fileErrorExists");
      break;
    case CSL_CODE.unreadable:
      body = t("citations.picker.fileErrorUnreadable");
      break;
    case CSL_CODE.notCslFile:
      body = t("citations.picker.fileErrorNotStyle");
      break;
    default:
      body = error.message || t("citations.picker.fileErrorNotCsl");
  }
  return { title, body };
}

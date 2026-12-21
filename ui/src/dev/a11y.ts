/**
 * Automated accessibility checks for deep links (spec §4, Issue 5 §1.1).
 *
 * Runs axe-core once a screen is ready and dumps WebKit's computed
 * accessibility tree (`computedRole` / `computedName`, which WebKit exposes on
 * every element). The result is written by the Rust host when the screenshot
 * harness set `TW_A11Y_OUT` — `scripts/screens.sh --a11y`.
 *
 * Dev only: `screens.ts` imports this dynamically behind `import.meta.env.DEV`.
 */
import { call, commands } from "~/ipc/client";

export type AxNode = {
  role: string;
  name: string;
  tag: string;
  /** Accessible value (text field content, slider position). */
  value?: string;
  level?: number;
  checked?: boolean | "mixed";
  selected?: boolean;
  disabled?: boolean;
  expanded?: boolean;
  focusable?: boolean;
  children: AxNode[];
};

export type A11yViolation = {
  id: string;
  impact: string | null;
  help: string;
  nodes: number;
  targets: string[];
};

export type A11yReport = {
  screen: string | null;
  url: string;
  /** axe-core version that produced the result. */
  axe: string;
  /** `computed` = WebKit's accessibility API; `dom` = semantic DOM fallback. */
  axSource: "computed" | "dom";
  violations: A11yViolation[];
  counts: { total: number; critical: number; serious: number; moderate: number; minor: number };
  timings: { axe_ms: number; tree_ms: number };
  ax: AxNode[];
};

/** Run the checks when the harness asked for them; otherwise a no-op. */
export async function runA11yChecks(screen: string | null): Promise<void> {
  if (!import.meta.env.DEV) return;
  const target = await call(commands.devA11yTarget());
  if (!target.ok || !target.data) return;

  try {
    const axe = await import("axe-core");
    const t0 = performance.now();
    const result = await axe.run(document, {
      resultTypes: ["violations"],
      // The app's WebKit shell has no iframes; keep runs short and deterministic.
      iframes: false,
      preload: false,
    });
    const axeMs = Math.round(performance.now() - t0);
    const violations: A11yViolation[] = result.violations.map((v) => ({
      id: v.id,
      impact: v.impact ?? null,
      help: v.help,
      nodes: v.nodes.length,
      targets: v.nodes.slice(0, 5).map((n) => n.target.join(" ")),
    }));
    const count = (impact: string) => violations.filter((v) => v.impact === impact).reduce((n, v) => n + v.nodes, 0);
    const t1 = performance.now();
    const ax = accessibilityTree(document.body);
    const report: A11yReport = {
      screen,
      url: location.href,
      axe: axe.version,
      axSource: hasComputedRole() ? "computed" : "dom",
      violations,
      counts: {
        total: violations.reduce((n, v) => n + v.nodes, 0),
        critical: count("critical"),
        serious: count("serious"),
        moderate: count("moderate"),
        minor: count("minor"),
      },
      timings: { axe_ms: axeMs, tree_ms: Math.round(performance.now() - t1) },
      ax,
    };
    const written = await call(commands.devA11yReport(JSON.stringify(report)));
    if (!written.ok) console.error(`[a11y] report failed: ${written.error.message}`);
  } catch (e) {
    console.error("[a11y] checks failed", e);
  }
}

// Roles that carry no information VoiceOver would announce; their children are
// re-parented to the nearest meaningful ancestor.
const SKIP_ROLES = new Set(["generic", "none", "presentation", "InlineTextBox", "LineBreak", "RootWebArea"]);
// Structural roles stay in the dump even without a name (lists, tables, landmarks).
const STRUCTURAL = new Set([
  "list",
  "listitem",
  "table",
  "row",
  "cell",
  "columnheader",
  "rowgroup",
  "grid",
  "gridcell",
  "navigation",
  "main",
  "banner",
  "contentinfo",
  "form",
  "search",
  "dialog",
  "group",
  "radiogroup",
  "tablist",
  "tabpanel",
  "menu",
  "menubar",
  "toolbar",
  "tree",
  "treeitem",
]);
const MAX_NODES = 5000;

const TAG_ROLES: Record<string, string> = {
  a: "link",
  button: "button",
  input: "textbox",
  textarea: "textbox",
  select: "combobox",
  h1: "heading",
  h2: "heading",
  h3: "heading",
  h4: "heading",
  h5: "heading",
  h6: "heading",
  img: "img",
  ul: "list",
  ol: "list",
  li: "listitem",
  nav: "navigation",
  main: "main",
  aside: "complementary",
  header: "banner",
  footer: "contentinfo",
  form: "form",
  table: "table",
  thead: "rowgroup",
  tbody: "rowgroup",
  tr: "row",
  th: "columnheader",
  td: "cell",
  dialog: "dialog",
  summary: "button",
  fieldset: "group",
};

const INPUT_ROLES: Record<string, string> = {
  checkbox: "checkbox",
  radio: "radio",
  range: "slider",
  button: "button",
  submit: "button",
  search: "searchbox",
};

/** WebKit exposes computedRole/computedName in Safari, but not in every WKWebView build. */
function hasComputedRole(): boolean {
  return typeof (Element.prototype as Element & { computedRole?: unknown }).computedRole === "string";
}

/** WebKit's computed accessibility tree (semantic DOM fallback where unavailable). */
export function accessibilityTree(root: Element): AxNode[] {
  let budget = MAX_NODES;
  const walk = (el: Element): AxNode[] => {
    if (budget <= 0) return [];
    if (el.getAttribute("aria-hidden") === "true" && el !== root) return [];
    const own = nodeFor(el);
    const children = [...el.children].flatMap(walk);
    if (own) {
      budget--;
      own.children = children;
      return [own];
    }
    return children;
  };
  return walk(root);
}

function nodeFor(el: Element): AxNode | null {
  const withAx = el as Element & { computedRole?: unknown; computedName?: unknown };
  const role =
    (typeof withAx.computedRole === "string" ? withAx.computedRole : "") || el.getAttribute("role") || semanticRole(el);
  const name =
    (typeof withAx.computedName === "string" ? withAx.computedName : "") || semanticName(el, role);
  const focusable = isFocusable(el);
  if (!role || (SKIP_ROLES.has(role) && !name && !focusable)) return null;
  if (!name && !focusable && !STRUCTURAL.has(role)) return null;

  const node: AxNode = { role, name: truncate(name), tag: el.tagName.toLowerCase(), children: [] };
  const value = el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement ? el.value : el.getAttribute("aria-valuenow");
  if (value) node.value = truncate(value);

  const level = el.getAttribute("aria-level") ?? el.tagName.match(/^H([1-6])$/)?.[1];
  if (level) node.level = Number(level);

  const checked = el.getAttribute("aria-checked");
  if (checked) node.checked = checked === "mixed" ? "mixed" : checked === "true";
  else if (el instanceof HTMLInputElement && (el.type === "checkbox" || el.type === "radio")) node.checked = el.checked;

  const selected = el.getAttribute("aria-selected");
  if (selected) node.selected = selected === "true";
  const disabled = el.getAttribute("aria-disabled");
  if (disabled) node.disabled = disabled === "true";
  else if (el instanceof HTMLButtonElement || el instanceof HTMLInputElement) node.disabled = el.disabled;
  const expanded = el.getAttribute("aria-expanded");
  if (expanded) node.expanded = expanded === "true";
  if (focusable) node.focusable = true;
  return node;
}

function semanticRole(el: Element): string {
  if (el instanceof HTMLInputElement) return INPUT_ROLES[el.type] ?? "textbox";
  if (el instanceof HTMLAnchorElement) return el.hasAttribute("href") ? "link" : "";
  return TAG_ROLES[el.tagName.toLowerCase()] ?? "";
}

function semanticName(el: Element, role: string): string {
  const labelledBy = el.getAttribute("aria-labelledby");
  if (labelledBy) {
    const text = labelledBy
      .split(/\s+/)
      .map((id) => document.getElementById(id)?.textContent ?? "")
      .join(" ");
    if (text.trim()) return text;
  }
  const aria = el.getAttribute("aria-label");
  if (aria?.trim()) return aria;
  if (el instanceof HTMLImageElement && el.alt.trim()) return el.alt;
  if (el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement || el instanceof HTMLSelectElement) {
    const label = el.labels?.[0]?.textContent ?? el.getAttribute("placeholder") ?? el.getAttribute("title") ?? "";
    if (label.trim()) return label;
  }
  if (NAMED_ROLES.has(role)) {
    const text = el.textContent ?? "";
    if (text.trim()) return text;
  }
  const title = el.getAttribute("title");
  return title?.trim() ?? "";
}

// Roles VoiceOver announces with the element's text as its accessible name.
const NAMED_ROLES = new Set([
  "button",
  "link",
  "heading",
  "option",
  "tab",
  "menuitem",
  "menuitemcheckbox",
  "menuitemradio",
  "checkbox",
  "radio",
  "switch",
  "treeitem",
  "cell",
  "columnheader",
  "rowheader",
  "listitem",
  "status",
  "alert",
  "tooltip",
]);

function isFocusable(el: Element): boolean {
  const tabindex = el.getAttribute("tabindex");
  if (tabindex === "-1") return false;
  if (tabindex !== null) return true;
  return el.matches("a[href], button, input, select, textarea, summary, [contenteditable='true']");
}

function truncate(text: string): string {
  return text.replace(/\s+/g, " ").trim().slice(0, 160);
}

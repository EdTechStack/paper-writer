/**
 * Toolbar content API. A view calls `useToolbar(() => ({ ... }))` while it is
 * mounted; the latest registration wins and is removed on cleanup.
 *
 *   useToolbar(() => ({
 *     title: "Library",
 *     subtitle: "128 papers · 1,412 highlights",
 *     trailing: <><SearchField variant="toolbar" … /></>,
 *     actions: <><Button variant="create" label="Add Paper" … /></>,
 *     layout: { side: 340 },
 *   }));
 */
import { createSignal, onCleanup, type Accessor, type JSX } from "solid-js";

/**
 * Mirrors the body's two columns: a flexible list and a fixed side pane on the
 * right. The first column's controls end at the list edge minus `gutter`, the
 * `actions` at the toolbar's right edge minus `gutter` (05a rule 5). The side
 * column is at least `side` px wide and never narrower than its actions, so a
 * narrow window shrinks the list side, not the actions.
 */
export type ToolbarLayout = {
  /** Width of the body's right pane in px (Library inspector 340, Citations studio 360); omit when it is hidden. */
  side?: number;
  /** Content inset inside each column (project 20, panes 12/16). */
  gutter?: number;
};

export type ToolbarConfig = {
  title: JSX.Element;
  subtitle?: JSX.Element;
  /** Inline control after a text subtitle (History: "· Retry"); shown as is, not typed. */
  subtitleAfter?: JSX.Element;
  /** Controls after the title, on the list / content side. */
  trailing?: JSX.Element;
  /** Item actions at the right edge of the last column (`layout` only). */
  actions?: JSX.Element;
  /** Optional two-column body mirror; see `ToolbarLayout`. */
  layout?: ToolbarLayout;
  /** Gap between the title and trailing controls (home 00B uses 8). */
  gap?: number;
  /**
   * The view draws its own pane headers in the toolbar band (04A: form header
   * + preview header). The shell toolbar returns while the sidebar is
   * collapsed, since it holds the "Show sidebar" button.
   */
  hidden?: boolean;
};

const [stack, setStack] = createSignal<Array<{ id: number; get: Accessor<ToolbarConfig> }>>([]);
let seq = 0;

export function useToolbar(config: Accessor<ToolbarConfig>) {
  const id = ++seq;
  setStack((s) => [...s, { id, get: config }]);
  onCleanup(() => setStack((s) => s.filter((e) => e.id !== id)));
}

/** The active toolbar config (top of the stack), if any view registered one. */
export function activeToolbar(): ToolbarConfig | undefined {
  const s = stack();
  return s.length ? s[s.length - 1]!.get() : undefined;
}

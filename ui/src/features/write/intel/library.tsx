/**
 * Issue 3 editor integrations (§9): the library `@` provider (03I) with its ⌘↩
 * highlight picker, the `@key` hover popover (title, authors, first highlight,
 * Open / Show in Library) and the "Add to refs.bib…" quick fix (opens the Add
 * Paper sheet with the key prefilled, via `openAddPaper`).
 */
import { EditorView, hoverTooltip } from "@codemirror/view";
import { createSignal } from "solid-js";
import { render } from "solid-js/web";
import { MenuPopover } from "~/components";
import { overlayRoot } from "~/components/lib/overlay";
import { openAddPaper } from "~/features/research/addPaperRequest";
import { t } from "~/i18n";
import { citationContext, pdfPage } from "~/features/research/actions";
import { citationText, pagesFromLabels } from "~/features/research/format";
import { cachedPaper, paperActions, paperPopoverTheme, renderPaperPopover } from "~/features/research/paperPopover";
import { call, commands, type CiteContext, type HighlightDto } from "~/ipc/client";
import { registerCompletionProvider, registerEditorExtension, type CompletionRow, type EditorContext } from "../seams";
import { createLibraryProvider, type LibraryProvider } from "./completion/libraryProvider";
import { singleCiteCommandAt } from "./completion/latexCites";
import { setAddReferenceHandler } from "./diagnostics/fixes";
import { intelContext } from "./diagnostics/extension";
import { citeKeyAt, setLibraryKeyCheck } from "./citeKey";

export const CITE_HOVER_MS = 350;

// ── ⌘↩ highlight picker ─────────────────────────────────────────────────────

type Picker = {
  view: EditorView;
  projectId: string;
  context: CiteContext;
  /** Printed labels of the paper's PDF (null = command failed → PDF page fallback). */
  labels?: string[] | null;
  citekey: string;
  from: number;
  to: number;
  rect: { x: number; y: number; width: number; height: number };
  highlights: HighlightDto[];
};
const [picker, setPicker] = createSignal<Picker | null>(null);
let hostMounted = false;

function PickerHost() {
  const items = () =>
    (picker()?.highlights ?? []).map((h) => ({
      id: h.id,
      label: h.text.length > 90 ? `“${h.text.slice(0, 88)}…”` : `“${h.text}”`,
      subtitle: [`p. ${h.page + 1}`, h.section].filter(Boolean).join(" · "),
    }));
  return (
    <MenuPopover
      open={!!picker()}
      onClose={() => {
        const p = picker();
        setPicker(null);
        p?.view.focus();
      }}
      anchor={() => picker()?.rect ?? null}
      placement="bottom-start"
      width={380}
      label={t("write.intel.quoteHighlight")}
      filterable
      items={[{ kind: "header", label: t("write.intel.quoteFrom", { citekey: picker()?.citekey ?? "" }) }, ...items()]}
      onSelect={(id) => {
        const p = picker();
        const h = p?.highlights.find((x) => x.id === id);
        if (p && h) insertQuote(p, h);
      }}
    />
  );
}

/** Replace the typed `@query` with the quote and record the anchor on the highlight. */
export function insertQuote(
  p: Pick<Picker, "view" | "projectId" | "context" | "labels" | "citekey" | "from" | "to">,
  h: HighlightDto,
) {
  const pages = p.labels ? pagesFromLabels(p.labels, h.page) : pdfPage(h.page);
  const text = citationText({
    context: p.context,
    keys: [p.citekey],
    pages,
    quote: h.kind === "area" ? null : h.text,
    form: "normal",
  });
  p.view.dispatch({
    changes: { from: p.from, to: p.to, insert: text },
    selection: { anchor: p.from + text.length },
    userEvent: "input.complete",
    scrollIntoView: true,
  });
  p.view.focus();
  const ctx = p.view.state.facet(intelContext);
  const line = p.view.state.doc.lineAt(p.from).number;
  if (ctx)
    void call(
      commands.highlightUpdate(p.projectId, p.citekey, h.id, {
        color: null,
        note: null,
        add_used_in: { file: ctx.path(), quote: { exact: text.slice(0, 80), prefix: "", suffix: "" }, line_hint: line },
      }),
    );
}

async function openPicker(view: EditorView, row: CompletionRow, from: number, to: number) {
  const ctx = view.state.facet(intelContext);
  const key = (row.subtitle ?? row.apply).replace(/^@/, "");
  if (!ctx) return;
  const r = await call(commands.highlightsList(ctx.projectId, key));
  const highlights = r.ok ? r.data.filter((h) => h.text.trim()) : [];
  if (!highlights.length) {
    // Nothing to quote: cite instead (same as ↩, replacing only the typed key).
    view.dispatch({ changes: { from, to, insert: row.apply }, selection: { anchor: from + row.apply.length } });
    return;
  }
  // Inside `\autocite{…}` the quote replaces the whole command (read now: the text grew while typing).
  const range = row.inCiteCommand ? singleCiteCommandAt(view.state.doc.toString(), to) : { from, to };
  if (!range) return;
  // Read the live context and printed pages before the picker opens, so choosing a highlight inserts synchronously.
  const [context, printed] = await Promise.all([
    citationContext(ctx.projectId, ctx.path()),
    call(commands.libraryPrintedPages(ctx.projectId, key)),
  ]);
  if (!context) return;
  const labels = printed.ok ? printed.data.labels : null;
  const c = view.coordsAtPos(range.from);
  if (!hostMounted) {
    hostMounted = true;
    const el = document.createElement("div");
    overlayRoot().append(el);
    render(() => <PickerHost />, el);
  }
  setPicker({
    view,
    projectId: ctx.projectId,
    context,
    labels,
    citekey: key,
    from: range.from,
    to: range.to,
    rect: c ? { x: c.left, y: c.top, width: 1, height: c.bottom - c.top } : { x: 0, y: 0, width: 0, height: 0 },
    highlights,
  });
}

// ── Hover ───────────────────────────────────────────────────────────────────

function citeHover(ctx: EditorContext, provider: LibraryProvider) {
  return hoverTooltip(
    async (view, pos) => {
      const line = view.state.doc.lineAt(pos);
      const c = citeKeyAt(line.text, line.from, pos);
      if (!c) return null;
      const known = provider.peek(ctx.projectId)?.some((x) => x.citekey === c.key);
      if (!known) return null; // refs.bib-only keys + labels: typst-ide's tooltip.
      const d = await cachedPaper(ctx.projectId, c.key);
      return {
        pos: c.from,
        end: c.to,
        above: true,
        create: () => ({
          dom: wrap(renderPaperPopover(c.key, d, paperActions(() => ctx.projectId))),
        }),
      };
    },
    { hoverTime: CITE_HOVER_MS, hideOnChange: true },
  );
}

function wrap(inner: HTMLElement): HTMLElement {
  const dom = document.createElement("div");
  // The typst-ide hover card (`.tw-hover`: glass, radius 8) without its padding/size limits.
  dom.className = "tw-hover tw-cite-hover";
  dom.append(inner);
  return dom;
}

const citeHoverTheme = EditorView.theme({
  ".tw-hover.tw-cite-hover": { padding: "0", maxWidth: "none", maxHeight: "none", borderRadius: "var(--r-pop)" },
});

// ── Install ─────────────────────────────────────────────────────────────────

let installed = false;

export function installLibraryIntel(provider: LibraryProvider = createLibraryProvider()) {
  if (installed) return provider;
  installed = true;
  provider.onAlternative = (key, row, at) => {
    if (key !== "mod") return false;
    void openPicker(at.view, row, at.from, at.to);
    return true;
  };
  setLibraryKeyCheck((pid, key) => !!provider.peek(pid)?.some((c) => c.citekey === key));
  registerCompletionProvider(provider);
  registerEditorExtension("intel.library", (ctx) => {
    const path = ctx.path();
    if (!path.endsWith(".typ") && !path.endsWith(".tex")) return [];
    provider.prefetch(ctx.projectId);
    if (!path.endsWith(".typ")) return [];
    return [citeHover(ctx, provider), paperPopoverTheme, citeHoverTheme];
  });
  setAddReferenceHandler((projectId, key) => openAddPaper({ projectId, citekey: key }));
  return provider;
}

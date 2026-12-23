/**
 * Built-in completion provider (priority 0): typst-ide through `engine_complete`
 * (functions, parameters, `@` labels, fonts, packages, symbols, syntax snippets).
 *
 * typst-ide returns every completion valid at the position, unfiltered, so the
 * provider filters by the typed token itself (prefix > substring > subsequence,
 * keeping typst-ide's order inside each group). While the user keeps extending
 * the same token, the last engine answer is re-filtered locally instead of
 * asking the engine again.
 */
import { call, commands, type CompletionDto, type CompletionList } from "~/ipc/client";
import { KEY_LABELS } from "~/shell/keyboardMap";
import type { CompletionProvider, CompletionRequest, CompletionResponse, CompletionRow } from "../../seams";
import { hasPlaceholders, toCmSnippet } from "./snippet";

export const TYPST_PROVIDER_ID = "typst-ide";

type Cache = { key: string; list: CompletionList };

/** Rank `items` for the typed token; `null` drops the item. Exported for tests. */
export function filterCompletions(items: readonly CompletionDto[], typed: string): CompletionDto[] {
  if (!typed) return [...items];
  const lower = typed.toLowerCase();
  const scored: { item: CompletionDto; score: number; i: number }[] = [];
  items.forEach((item, i) => {
    const label = item.label;
    const l = label.toLowerCase();
    let score: number | null = null;
    if (label.startsWith(typed)) score = 0;
    else if (l.startsWith(lower)) score = 1;
    else if (l.includes(lower)) score = 2;
    else if (isSubsequence(lower, l)) score = 3;
    if (score !== null) scored.push({ item, score, i });
  });
  scored.sort((a, b) => a.score - b.score || a.i - b.i);
  return scored.map((s) => s.item);
}

function isSubsequence(needle: string, hay: string): boolean {
  let j = 0;
  for (let i = 0; i < hay.length && j < needle.length; i++) if (hay[i] === needle[j]) j++;
  return j === needle.length;
}

/** typst-ide item → popover row. */
export function toRow(item: CompletionDto): CompletionRow {
  const apply = item.apply ?? item.label;
  const snippet = hasPlaceholders(apply);
  const glyph = item.kind === "symbol" && item.symbol ? `:${item.symbol}` : "";
  return {
    title: item.label,
    meta: item.detail ? firstLine(item.detail) : undefined,
    thumb: { kind: "icon", name: `typst-${item.kind}${glyph}` },
    apply: snippet ? toCmSnippet(apply) : apply,
    snippet,
  };
}

/** First paragraph on one line (values like `(\n  variant: "master", …)` collapse too). */
function firstLine(text: string): string {
  const line = text
    .trim()
    .split(/\n\s*\n/)[0]!
    .replace(/\s+/g, " ")
    .replace(/\( /g, "(");
  return line.length > 120 ? line.slice(0, 119) + "…" : line;
}

export function createTypstProvider(
  fetch: (req: CompletionRequest) => Promise<CompletionList | null> = async (req) => {
    const r = await call(commands.engineComplete(req.projectId, req.path, req.offset, req.explicit));
    return r.ok ? r.data : null;
  },
): CompletionProvider {
  let cache: Cache | null = null;

  return {
    id: TYPST_PROVIDER_ID,
    priority: 0,
    hints: `${KEY_LABELS.enter} insert · ${KEY_LABELS.tab} next field · esc close`,
    async complete(req): Promise<CompletionResponse | null> {
      let list: CompletionList | null = null;
      if (cache && !req.explicit) {
        const c = cache;
        const typed = typedSince(req, c.list.from);
        if (typed !== null && /^[\w.-]*$/.test(typed) && c.key === cacheKey(req, c.list.from, typed))
          list = c.list;
      }
      if (!list) {
        list = await fetch(req);
        if (req.signal.aborted || !list) return null;
        const typed = typedSince(req, list.from);
        cache = typed === null ? null : { key: cacheKey(req, list.from, typed), list };
      }
      const typed = typedSince(req, list.from) ?? "";
      const items = filterCompletions(list.items, typed);
      if (!items.length) return null;
      // An exact single match of what's already typed isn't worth a popover.
      if (!req.explicit && items.length === 1 && items[0]!.label === typed && !items[0]!.apply) return null;
      const engine = req.path.endsWith(".tex") ? "LaTeX" : "Typst";
      return {
        from: list.from,
        rows: items.map(toRow),
        source: `${engine} · ${items.length} ${items.length === 1 ? "suggestion" : "suggestions"}`,
      };
    },
  };
}

/** Text between `from` and the cursor, if it lies on the cursor's line. */
function typedSince(req: CompletionRequest, from: number): string | null {
  const n = req.offset - from;
  if (n < 0 || n > req.lineBefore.length) return null;
  return req.lineBefore.slice(req.lineBefore.length - n);
}

function cacheKey(req: CompletionRequest, from: number, typed: string): string {
  return `${req.projectId}\u0000${req.path}\u0000${from}\u0000${req.lineBefore.slice(0, req.lineBefore.length - typed.length)}`;
}

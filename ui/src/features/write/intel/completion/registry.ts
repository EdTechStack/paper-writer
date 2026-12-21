/**
 * Completion provider resolution (pure, unit-tested). See the module header of
 * `~/features/write/intel` for the provider contract.
 *
 * Semantics:
 * - Providers whose `trigger` doesn't match the text before the cursor are not asked.
 * - All eligible providers are asked **in parallel** with the same `AbortSignal`.
 * - The answer comes from the **highest-priority provider that returns at least
 *   one row** ("higher wins"; ties keep registration order). For a plain
 *   (ungrouped) winner we don't wait for lower-priority providers.
 * - **Grouped** winners (`groups` set or rows carrying `group`, Issue 2b §B3) are
 *   merged with every other grouped answer: groups ordered by provider priority,
 *   then by each provider's own order; a group label several providers use is
 *   one group (higher provider's rows first). A row whose `apply` a higher
 *   provider already offers is dropped (Issue 3: library papers vs. refs.bib).
 *   Ungrouped answers (typst-ide's `@` labels) are not shown next to them.
 * - A provider that throws or rejects counts as "no answer" (logged in dev).
 * - Aborted requests resolve to `null`.
 */
import type {
  CompletionGroup,
  CompletionProvider,
  CompletionRequest,
  CompletionResponse,
  CompletionRow,
} from "../../seams";

/** One row of the merged answer with the provider (and `from`) it came from. */
export type ResolvedItem = { row: CompletionRow; provider: CompletionProvider; from: number };

export type ResolvedCompletion = CompletionResponse & {
  /** The winning (highest-priority) provider. */
  provider: CompletionProvider;
  /** `rows` with their origin (several providers for merged grouped answers). */
  items: ResolvedItem[];
};

/** Providers that want to be asked for this request, highest priority first (stable). */
export function eligibleProviders(
  providers: readonly CompletionProvider[],
  lineBefore: string,
): CompletionProvider[] {
  return providers
    .map((p, i) => ({ p, i }))
    .filter(({ p }) => !p.trigger || p.trigger.test(lineBefore))
    .sort((a, b) => b.p.priority - a.p.priority || a.i - b.i)
    .map(({ p }) => p);
}

export const isGrouped = (r: CompletionResponse) => !!r.groups?.length || r.rows.some((x) => x.group !== undefined);

export async function resolveCompletion(
  providers: readonly CompletionProvider[],
  req: CompletionRequest,
): Promise<ResolvedCompletion | null> {
  const asked = eligibleProviders(providers, req.lineBefore);
  if (!asked.length) return null;
  const pending = asked.map((p) =>
    Promise.resolve()
      .then(() => p.complete(req))
      .catch((e: unknown) => {
        if (!req.signal.aborted && import.meta.env.DEV)
          console.warn(`[completion] provider ${p.id} failed`, e);
        return null;
      }),
  );
  for (let i = 0; i < asked.length; i++) {
    const r = await pending[i]!;
    if (req.signal.aborted) return null;
    if (!r || !r.rows.length) continue;
    const provider = asked[i]!;
    if (!isGrouped(r)) {
      return { ...r, provider, items: r.rows.map((row) => ({ row, provider, from: r.from })) };
    }
    const rest = await Promise.all(pending.slice(i + 1));
    if (req.signal.aborted) return null;
    const answers = [{ provider, response: r }];
    rest.forEach((x, k) => {
      if (x && x.rows.length && isGrouped(x)) answers.push({ provider: asked[i + 1 + k]!, response: x });
    });
    return mergeGrouped(answers);
  }
  return null;
}

/** Merge grouped answers given in priority order (exported for tests). */
export function mergeGrouped(
  answers: readonly { provider: CompletionProvider; response: CompletionResponse }[],
): ResolvedCompletion {
  const order: string[] = [];
  const byGroup = new Map<string, { total: number; items: ResolvedItem[] }>();
  const seen = new Set<string>();
  for (const { provider, response } of answers) {
    const totals = new Map((response.groups ?? []).map((g) => [g.label, g.total]));
    // The provider's own group order: its `groups`, then labels only seen on rows.
    const labels = [...totals.keys()];
    for (const row of response.rows) if (!labels.includes(row.group ?? "")) labels.push(row.group ?? "");
    for (const label of labels) {
      let g = byGroup.get(label);
      if (!g) {
        g = { total: 0, items: [] };
        byGroup.set(label, g);
        order.push(label);
      }
      const rows = response.rows.filter((row) => (row.group ?? "") === label && !seen.has(row.apply));
      rows.forEach((row) => seen.add(row.apply));
      g.total += totals.get(label) ?? rows.length;
      g.items.push(...rows.map((row) => ({ row, provider, from: response.from })));
    }
  }
  const items: ResolvedItem[] = [];
  const groups: CompletionGroup[] = [];
  for (const label of order) {
    const g = byGroup.get(label)!;
    if (!g.items.length) continue;
    items.push(...g.items);
    if (label) groups.push({ label, total: g.total });
  }
  const first = answers[0]!;
  return {
    from: first.response.from,
    rows: items.map((x) => x.row),
    groups,
    source: first.response.source,
    provider: first.provider,
    items,
  };
}

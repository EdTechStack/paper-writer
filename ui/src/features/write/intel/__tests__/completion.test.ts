import { describe, expect, it, vi } from "vitest";
import { EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { completionStatus, currentCompletions, selectedCompletion } from "@codemirror/autocomplete";
import type { CompletionDto } from "~/ipc/client";
import type { CompletionProvider, CompletionRequest, EditorContext } from "../../seams";
import { eligibleProviders, resolveCompletion } from "../completion/registry";
import { hasPlaceholders, snippetPreview, toCmSnippet } from "../completion/snippet";
import { createTypstProvider, filterCompletions, toRow } from "../completion/typstProvider";
import {
  applyAlternative,
  completionExtension,
  completionSource,
  type TwCompletion,
} from "../completion/extension";
import { CompletionContext } from "@codemirror/autocomplete";

const req = (over: Partial<CompletionRequest> = {}): CompletionRequest => ({
  projectId: "p",
  path: "main.typ",
  offset: 4,
  lineBefore: "@asa",
  explicit: false,
  signal: new AbortController().signal,
  ...over,
});

const provider = (
  id: string,
  priority: number,
  rows: string[] | null,
  extra: Partial<CompletionProvider> = {},
) =>
  ({
    id,
    priority,
    complete: vi.fn(async () => (rows ? { from: 0, rows: rows.map((t) => ({ title: t, apply: t })) } : null)),
    ...extra,
  }) satisfies CompletionProvider;

describe("snippet conversion", () => {
  it("keeps typst-ide placeholders as CM fields", () => {
    expect(toCmSnippet("figure(${body})")).toBe("figure(${body})");
    expect(toCmSnippet("image(${}, width: ${})")).toBe("image(${}, width: ${})");
  });

  it("escapes literal braces so `#{` / `${` in Typst never become fields", () => {
    expect(toCmSnippet("{ ${} }")).toBe("\\{ ${} \\}");
    expect(toCmSnippet("#{x}")).toBe("#\\{x\\}");
    expect(toCmSnippet("for ${value} in ${(1, 2, 3)} {\n\t${}\n}")).toBe(
      "for ${value} in ${(1, 2, 3)} \\{\n\t${}\n\\}",
    );
  });

  it("detects placeholders and previews text", () => {
    expect(hasPlaceholders("lorem(${count})")).toBe(true);
    expect(hasPlaceholders("lorem")).toBe(false);
    expect(snippetPreview("lorem(${count})")).toBe("lorem(count)");
  });

  it("produces templates CM inserts correctly", async () => {
    const { snippet } = await import("@codemirror/autocomplete");
    const view = new EditorView({ state: EditorState.create({ doc: "#fi" }) });
    snippet(toCmSnippet("figure(${body}) { ${} }"))(view, null, 1, 3);
    expect(view.state.doc.toString()).toBe("#figure(body) {  }");
    // First field (`body`) is selected.
    const sel = view.state.selection.main;
    expect(view.state.sliceDoc(sel.from, sel.to)).toBe("body");
    view.destroy();
  });
});

describe("provider registry", () => {
  it("filters by trigger and orders by priority (stable)", () => {
    const a = provider("a", 0, []);
    const b = provider("b", 10, [], { trigger: /@[\w]*$/ });
    const c = provider("c", 0, []);
    expect(eligibleProviders([a, b, c], "@asa").map((p) => p.id)).toEqual(["b", "a", "c"]);
    expect(eligibleProviders([a, b, c], "#fig").map((p) => p.id)).toEqual(["a", "c"]);
  });

  it("higher priority wins when it has rows", async () => {
    const lib = provider("library", 10, ["Tessera"], { trigger: /@\w*$/ });
    const ide = provider("typst-ide", 0, ["fig:one"]);
    const r = await resolveCompletion([ide, lib], req());
    expect(r?.provider.id).toBe("library");
    expect(r?.rows.map((x) => x.title)).toEqual(["Tessera"]);
    // Both were asked in parallel.
    expect(ide.complete).toHaveBeenCalled();
  });

  it("falls back to lower priority when the winner is empty, null or throws", async () => {
    const empty = provider("empty", 10, []);
    const none = provider("none", 5, null);
    const broken: CompletionProvider = {
      id: "broken",
      priority: 3,
      complete: async () => Promise.reject(new Error("x")),
    };
    const ide = provider("typst-ide", 0, ["figure"]);
    const r = await resolveCompletion([ide, broken, none, empty], req());
    expect(r?.provider.id).toBe("typst-ide");
  });

  it("returns null once aborted", async () => {
    const ac = new AbortController();
    const slow: CompletionProvider = {
      id: "slow",
      priority: 0,
      complete: () =>
        new Promise((res) => setTimeout(() => res({ from: 0, rows: [{ title: "x", apply: "x" }] }), 5)),
    };
    const p = resolveCompletion([slow], req({ signal: ac.signal }));
    ac.abort();
    expect(await p).toBeNull();
  });
});

const items: CompletionDto[] = [
  {
    kind: "func",
    label: "figure",
    apply: "figure(${body})",
    detail: "A figure with an optional caption.\n\nMore.",
    symbol: null,
  },
  { kind: "func", label: "footnote", apply: "footnote[${}]", detail: null, symbol: null },
  { kind: "func", label: "image", apply: null, detail: "An image.", symbol: null },
  { kind: "symbol", label: "arrow.r", apply: null, detail: null, symbol: "→" },
];

describe("typst-ide provider", () => {
  it("ranks prefix > substring > subsequence and drops misses", () => {
    expect(filterCompletions(items, "f").map((i) => i.label)).toEqual(["figure", "footnote"]);
    expect(filterCompletions(items, "ag").map((i) => i.label)).toEqual(["image"]);
    expect(filterCompletions(items, "fte").map((i) => i.label)).toEqual(["footnote"]);
    expect(filterCompletions(items, "").length).toBe(4);
  });

  it("maps items to rows with kind badges and CM snippets", () => {
    expect(toRow(items[0]!)).toEqual({
      title: "figure",
      meta: "A figure with an optional caption.",
      thumb: { kind: "icon", name: "typst-func" },
      apply: "figure(${body})",
      snippet: true,
    });
    expect(toRow(items[3]!).thumb).toEqual({ kind: "icon", name: "typst-symbol:→" });
    expect(toRow(items[2]!)).toMatchObject({ apply: "image", snippet: false });
  });

  it("re-filters the cached engine answer while the token grows", async () => {
    const fetch = vi.fn(async () => ({ from: 1, items }));
    const p = createTypstProvider(fetch);
    const r1 = await p.complete(req({ offset: 2, lineBefore: "#f" }));
    expect(r1?.rows.map((r) => r.title)).toEqual(["figure", "footnote"]);
    const r2 = await p.complete(req({ offset: 3, lineBefore: "#fi" }));
    expect(r2?.rows.map((r) => r.title)).toEqual(["figure"]);
    expect(r2?.source).toBe("Typst · 1 suggestion");
    expect(fetch).toHaveBeenCalledTimes(1);
    // A different token start asks the engine again.
    await p.complete(req({ offset: 6, lineBefore: "x #f #i".slice(0, 6) }));
    expect(fetch).toHaveBeenCalledTimes(2);
  });
});

describe("CM integration", () => {
  const ctx = (view: () => EditorView | undefined): EditorContext => ({
    projectId: "p",
    path: () => "chapters/03.typ",
    view,
    rev: () => 1,
  });

  it("the source maps the winning provider's rows to completions", async () => {
    const lib = provider("library", 10, ["Tessera"], { trigger: /@\w*$/, hints: "↩ cite" });
    const state = EditorState.create({ doc: "see @asa" });
    const source = completionSource(
      ctx(() => undefined),
      () => [lib],
    );
    const result = await source(new CompletionContext(state, 8, false));
    expect(result?.options.map((o) => o.label)).toEqual(["Tessera"]);
    expect((result?.options[0] as TwCompletion).meta.hints).toBe("↩ cite");
    expect(result?.filter).toBe(false);
  });

  it("doesn't ask untriggered providers while typing prose", async () => {
    const ide = provider("typst-ide", 0, ["x"]);
    const state = EditorState.create({ doc: "Large lang" });
    const source = completionSource(
      ctx(() => undefined),
      () => [ide],
    );
    expect(await source(new CompletionContext(state, 10, false))).toBeNull();
    expect(ide.complete).not.toHaveBeenCalled();
    await source(new CompletionContext(state, 10, true));
    expect(ide.complete).toHaveBeenCalled();
  });

  it("⌥↩ applies the selected row's alternative", async () => {
    const { registerCompletionProvider } = await import("../../seams");
    const off = registerCompletionProvider({
      id: "lib-test",
      priority: 10,
      trigger: /@\w*$/,
      complete: async () => ({
        from: 4,
        rows: [
          { title: "Tessera", apply: "@corrigan2024segmentlevel", alternatives: { alt: "@corrigan2024segmentlevel[p.~3]" } },
        ],
      }),
    });
    const view: EditorView = new EditorView({
      state: EditorState.create({
        doc: "see @asa",
        selection: { anchor: 8 },
        extensions: completionExtension(ctx(() => undefined)),
      }),
      parent: document.body,
    });
    const { startCompletion } = await import("@codemirror/autocomplete");
    startCompletion(view);
    for (let i = 0; i < 50 && completionStatus(view.state) !== "active"; i++)
      await new Promise((r) => setTimeout(r, 20));
    expect(currentCompletions(view.state).map((c) => c.label)).toEqual(["Tessera"]);
    expect(selectedCompletion(view.state)).not.toBeNull();
    expect(applyAlternative(view, "mod")).toBe(false);
    expect(applyAlternative(view, "alt")).toBe(true);
    expect(view.state.doc.toString()).toBe("see @corrigan2024segmentlevel[p.~3]");
    view.destroy();
    off();
  });
});

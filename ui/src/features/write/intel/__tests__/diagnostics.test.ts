import { afterEach, describe, expect, it, vi } from "vitest";
import { ChangeSet, EditorState, Text, type Extension } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import type { CompileEvent, DiagnosticDto, QuickFix } from "~/ipc/client";
import { setEditorNav, type EditorContext } from "../../seams";
import { setWriteSessionForTests, type WriteSessionStore } from "../../session";
import {
  ChangeLog,
  entriesForPath,
  entryAt,
  mapEntries,
  splitTitle,
  underlineRange,
} from "../diagnostics/model";
import {
  applyFirstFix,
  diagnosticsExtension,
  diagnosticsField,
  diagnosticsFeed,
  dismissCard,
  intelContext,
  setDiagnosticsEffect,
} from "../diagnostics/extension";
import { relativePath, replacePathLiteral } from "../diagnostics/fixes";
import { createSignal } from "solid-js";
import { tapMotion } from "~/design/motion";
import { DiagnosticCard } from "../diagnostics/card";

const PATH = "chapters/03-retrieval.typ";
const LINE = "the whole output @abernathy2020selecting, Tessera @corrigan2024sirg.";
const DOC = `While Lattice-Sequence commits\n${LINE}\nNext line.`;
const KEY_FROM = DOC.indexOf("@corrigan2024sirg");
const KEY_TO = KEY_FROM + "@corrigan2024sirg".length;

const fix = (from: number, to: number, insert: string, path = PATH): QuickFix => ({
  title: "Fix",
  edits: [{ path, from, to, insert }],
  action: null,
});

const diag = (over: Partial<DiagnosticDto> = {}): DiagnosticDto => ({
  id: "d1",
  severity: "error",
  title: "Unknown citation key corrigan2024sirg",
  body: "Did you mean",
  suggestion: "@corrigan2024segmentlevel",
  message: "key `corrigan2024sirg` does not exist in the bibliography",
  hints: [],
  path: PATH,
  from: KEY_FROM,
  to: KEY_TO,
  line: 2,
  col: 42,
  fixes: [
    fix(KEY_FROM + 1, KEY_TO, "corrigan2024segmentlevel"),
    { title: "Add to refs.bib…", edits: [], action: null },
  ],
  ...over,
});

describe("diagnostic mapping", () => {
  it("keeps only this file's diagnostics, sorted, clamped", () => {
    const e = entriesForPath(
      [
        diag({ id: "b", from: 30, to: 32 }),
        diag({ id: "x", path: "main.typ" }),
        diag({ id: "a", from: 1, to: 3 }),
        diag({ id: "c", from: 900, to: 990 }),
      ],
      PATH,
      DOC.length,
    );
    expect(e.map((x) => x.dto.id)).toEqual(["a", "b", "c"]);
    expect(e[2]!.to).toBe(DOC.length);
  });

  it("maps ranges and fix edits through edits the compile hasn't seen", () => {
    const before = Text.of(DOC.split("\n"));
    // User typed "XY" at the start after the compile started.
    const pending = ChangeSet.of([{ from: 0, insert: "XY" }], before.length);
    const [e] = entriesForPath([diag()], PATH, DOC.length + 2, pending.desc);
    expect([e!.from, e!.to]).toEqual([KEY_FROM + 2, KEY_TO + 2]);
    expect(e!.fixes[0]!.edits[0]).toMatchObject({ from: KEY_FROM + 3, to: KEY_TO + 2 });
  });

  it("drops a diagnostic whose text was deleted meanwhile (would mislocate)", () => {
    const pending = ChangeSet.of([{ from: KEY_FROM - 2, to: KEY_TO + 1 }], DOC.length);
    expect(entriesForPath([diag()], PATH, DOC.length, pending.desc)).toEqual([]);
  });

  it("ChangeLog composes only changes newer than the cutoff", () => {
    const log = new ChangeLog();
    const a = ChangeSet.of([{ from: 0, insert: "a" }], 10);
    const b = ChangeSet.of([{ from: 0, insert: "b" }], 11);
    log.add(100, a);
    log.add(200, b);
    expect(log.since(150)!.length).toBe(11);
    expect(log.since(150)!.mapPos(5)).toBe(6);
    expect(log.since(50)!.mapPos(5)).toBe(7);
    expect(log.since(300)).toBeNull();
  });

  it("follows local edits and picks the entry at the cursor (errors first)", () => {
    const entries = entriesForPath(
      [diag(), diag({ id: "w", severity: "warning", from: KEY_FROM - 5, to: KEY_TO + 2 })],
      PATH,
      DOC.length,
    );
    expect(entryAt(entries, KEY_FROM + 3)?.dto.id).toBe("d1");
    expect(entryAt(entries, KEY_FROM - 3)?.dto.id).toBe("w");
    expect(entryAt(entries, 0)).toBeNull();
    const moved = mapEntries(entries, ChangeSet.of([{ from: 0, insert: "123" }], DOC.length));
    expect(moved.find((x) => x.dto.id === "d1")).toMatchObject({ from: KEY_FROM + 3, to: KEY_TO + 3 });
  });

  it("widens empty ranges to the adjacent token", () => {
    const doc = Text.of(["see #fi here", ""]);
    expect(underlineRange(doc, 6, 6)).toEqual([4, 7]);
    expect(underlineRange(doc, 13, 13)).toBeNull();
  });

  it("splits the title around the source token", () => {
    expect(splitTitle("Unknown citation key corrigan2024sirg", "@corrigan2024sirg")).toEqual([
      "Unknown citation key ",
      "corrigan2024sirg",
      "",
    ]);
    expect(splitTitle("Something else", "@x")).toBeNull();
  });

  it("relative paths for choose-file", () => {
    expect(relativePath("chapters/03.typ", "figures/a.png")).toBe("../figures/a.png");
    expect(relativePath("main.typ", "figures/a.png")).toBe("figures/a.png");
    expect(relativePath("chapters/03.typ", "chapters/b.typ")).toBe("b.typ");
  });
});

// ── Editor behavior ──────────────────────────────────────────────────────────

const ctx: EditorContext = { projectId: "p1", path: () => PATH, view: () => undefined, rev: () => 1 };
let views: EditorView[] = [];

function mkView(doc = DOC, cursor = 0, extra: Extension = []) {
  const view = new EditorView({
    state: EditorState.create({
      doc,
      selection: { anchor: cursor },
      extensions: [intelContext.of(ctx), diagnosticsExtension(), extra],
    }),
    parent: document.body,
  });
  views.push(view);
  return view;
}

function setDiags(view: EditorView, dtos: DiagnosticDto[]) {
  view.dispatch({ effects: setDiagnosticsEffect.of(entriesForPath(dtos, PATH, view.state.doc.length)) });
}

afterEach(() => {
  views.forEach((v) => v.destroy());
  views = [];
  setEditorNav(null);
  setWriteSessionForTests("p1", null);
});

const card = (view: EditorView) => view.dom.querySelector(".tw-diag-card");

describe("inline card", () => {
  it("underlines the error, tints the line and shows no card until the cursor enters", () => {
    const view = mkView();
    setDiags(view, [diag()]);
    expect(view.dom.querySelector(".tw-diag-mark.tw-diag-error")?.textContent).toBe("@corrigan2024sirg");
    expect(view.dom.querySelectorAll(".cm-line.tw-diag-line-error")).toHaveLength(1);
    expect(card(view)).toBeNull();
    view.dispatch({ selection: { anchor: KEY_FROM + 4 } });
    expect(card(view)?.textContent).toContain("Unknown citation key corrigan2024sirg");
    expect(card(view)?.querySelector(".tw-diag-code")?.textContent).toBe("corrigan2024sirg");
    expect(card(view)?.querySelector(".tw-diag-suggestion")?.textContent).toBe("@corrigan2024segmentlevel");
    expect([...card(view)!.querySelectorAll("button")].map((b) => b.textContent)).toEqual([
      "Fix",
      "Add to refs.bib…",
    ]);
    view.dispatch({ selection: { anchor: 0 } });
    expect(card(view)).toBeNull();
  });

  it("grows from the line marker and shrinks back when removed (C8)", () => {
    const seen: Array<Record<string, unknown>> = [];
    tapMotion((_el, to) => seen.push(to as Record<string, unknown>));
    const view = mkView(DOC, KEY_FROM + 2);
    const entry = entriesForPath([diag()], PATH, DOC.length)[0]!;
    const widget = new DiagnosticCard(entry, "@corrigan2024sirg", false, {
      fix: vi.fn(),
      toggleDetails: vi.fn(),
      showLog: vi.fn(),
      retry: vi.fn(),
    }, false);
    const row = widget.toDOM(view);
    const el = row.querySelector<HTMLElement>(".tw-diag-card")!;
    expect(el.style.transformOrigin).toBe("left center");
    expect(seen.some((to) => Array.isArray(to.scale) && (to.scale as number[])[0] === 0.96)).toBe(true);

    document.body.append(row);
    const spy = vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockReturnValue({
      left: 10,
      top: 20,
      width: 120,
      height: 40,
    } as DOMRect);
    widget.destroy(row);
    expect(seen.some((to) => to.opacity === 0 && to.scale === 0.96)).toBe(true);
    spy.mockRestore();
    row.remove();
    document.querySelectorAll('body > [aria-hidden="true"]').forEach((n) => n.remove());
    tapMotion(null);
  });

  it("Esc dismisses until the cursor leaves the range", () => {
    const view = mkView(DOC, KEY_FROM + 2);
    setDiags(view, [diag()]);
    expect(card(view)).not.toBeNull();
    expect(dismissCard(view)).toBe(true);
    expect(card(view)).toBeNull();
    view.dispatch({ selection: { anchor: KEY_FROM + 3 } });
    expect(card(view)).toBeNull();
    expect(dismissCard(view)).toBe(false);
    view.dispatch({ selection: { anchor: 0 } });
    view.dispatch({ selection: { anchor: KEY_FROM + 3 } });
    expect(card(view)).not.toBeNull();
  });

  it("stays away while typing, returns when the cursor moves", () => {
    const view = mkView(DOC, KEY_TO);
    view.dispatch({
      changes: { from: KEY_TO, insert: "x" },
      selection: { anchor: KEY_TO + 1 },
      userEvent: "input.type",
    });
    setDiags(view, [diag({ to: KEY_TO + 1 })]);
    expect(card(view)).toBeNull();
    view.dispatch({ selection: { anchor: KEY_TO - 1 }, userEvent: "select" });
    expect(card(view)).not.toBeNull();
  });

  it("⌘. applies the first fix as one undoable transaction", async () => {
    const { history, undo } = await import("@codemirror/commands");
    const view = mkView(DOC, KEY_FROM + 2, [history()]);
    setDiags(view, [diag()]);
    expect(applyFirstFix(view)).toBe(true);
    await Promise.resolve();
    expect(view.state.doc.line(2).text).toBe("the whole output @abernathy2020selecting, Tessera @corrigan2024segmentlevel.");
    expect(undo(view)).toBe(true);
    expect(view.state.doc.toString()).toBe(DOC);
  });

  it("the fix follows edits typed before it is applied", async () => {
    const view = mkView(DOC, 0);
    setDiags(view, [diag()]);
    view.dispatch({ changes: { from: 0, insert: ">> " } });
    view.dispatch({ selection: { anchor: KEY_FROM + 5 } });
    expect(applyFirstFix(view)).toBe(true);
    await Promise.resolve();
    expect(view.state.doc.line(2).text).toContain("@corrigan2024segmentlevel.");
  });

  it("clicking a fix button applies it without moving focus", async () => {
    const view = mkView(DOC, KEY_FROM + 2);
    setDiags(view, [diag()]);
    const btn = card(view)!.querySelector("button")!;
    const down = new MouseEvent("mousedown", { bubbles: true, cancelable: true });
    btn.dispatchEvent(down);
    expect(down.defaultPrevented).toBe(true);
    expect(btn.tabIndex).toBe(-1);
    btn.click();
    await Promise.resolve();
    expect(view.state.doc.toString()).toContain("@corrigan2024segmentlevel.");
  });

  it("fixes for other files and open-file actions go through editorNav", async () => {
    const open = vi.fn();
    setEditorNav({ open });
    const view = mkView(DOC, KEY_FROM + 2);
    setDiags(view, [
      diag({
        fixes: [
          {
            title: "Add to refs.bib…",
            edits: [],
            action: { kind: "open-file", path: "refs.bib", offset: 12 },
          },
        ],
      }),
    ]);
    expect(applyFirstFix(view)).toBe(true);
    await new Promise((r) => setTimeout(r, 0));
    expect(open).toHaveBeenCalledWith({ path: "refs.bib", offset: 12, center: true });
  });

  it("⌘. without a diagnostic at the cursor does nothing", () => {
    const view = mkView(DOC, 0);
    setDiags(view, [diag()]);
    expect(applyFirstFix(view)).toBe(false);
  });

  it("choose-file replaces the path literal relative to the file", () => {
    const doc = '#image("figures/missing.png")';
    const view = mkView(doc, 0);
    replacePathLiteral(view, { from: 7, to: doc.length - 1 }, PATH, "figures/real.png");
    expect(view.state.doc.toString()).toBe('#image("../figures/real.png")');
  });

  it("feeds diagnostics from the session's compile events", async () => {
    const [compile, setCompile] = createSignal<CompileEvent | null>(null);
    setWriteSessionForTests("p1", {
      compile,
      diagnostics: () => compile()?.diagnostics ?? [],
    } as unknown as WriteSessionStore);
    const view = mkView(DOC, 0);
    expect(view.plugin(diagnosticsFeed)).toBeTruthy();
    setCompile({
      project_id: "p1",
      rev: 3,
      ok: false,
      duration_ms: 20,
      pages: [],
      diagnostics: [diag(), diag({ id: "other", path: "main.typ" })],
      errors: 2,
      warnings: 0,
      stale: true,
      built_at: null,
    });
    await new Promise((r) => setTimeout(r, 0));
    expect(view.state.field(diagnosticsField).entries.map((e) => e.dto.id)).toEqual(["d1"]);
  });
});

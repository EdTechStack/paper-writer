import { EditorView } from "@codemirror/view";
import { render } from "@solidjs/testing-library";
import { createSignal } from "solid-js";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { PaperNoteDto, PaperNotePatch } from "~/ipc/client";
import { PaperNoteEditor } from "../PaperNoteEditor";

const initial = (): PaperNoteDto => ({
  headline: "RAG",
  relevance: "core",
  summary: "Old summary",
  questions: [{ text: "Open?", done: false }],
  edited: null,
});

function editors(container: HTMLElement): EditorView[] {
  return [...container.querySelectorAll<HTMLElement>(".cm-content")].map((el) => EditorView.findFromDOM(el)!);
}

function renderEditor(opts: { note?: PaperNoteDto; readOnly?: boolean; onPatch?: (p: Partial<PaperNotePatch>) => void } = {}) {
  const [note, setNote] = createSignal(opts.note ?? initial());
  const r = render(() => (
    <div>
      <PaperNoteEditor
        projectId="p"
        citekey="k"
        note={note()}
        readOnly={opts.readOnly}
        onPatch={(p) => opts.onPatch?.(p)}
      />
    </div>
  ));
  return { ...r, note, setNote, views: editors(r.container) };
}

afterEach(() => vi.useRealTimers());

describe("paper note editor (4b #6)", () => {
  it("saves edits in every body section (Summary and Open questions)", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    const onPatch = vi.fn<(p: Partial<PaperNotePatch>) => void>();
    const { views } = renderEditor({ onPatch });
    const [summary, questions] = views;

    summary!.dispatch({ changes: { from: summary!.state.doc.length, insert: " more" } });
    await vi.advanceTimersByTimeAsync(650);
    expect(onPatch).toHaveBeenCalledWith({ summary: "Old summary more" });

    questions!.dispatch({ changes: { from: questions!.state.doc.length, insert: " Why?" } });
    await vi.advanceTimersByTimeAsync(650);
    expect(onPatch).toHaveBeenCalledWith({ questions: [{ text: "Open? Why?", done: false }] });
  });

  it("keeps an unsaved draft when a detail reload echoes the last saved note", async () => {
    const { views, setNote } = renderEditor();
    const [summary, questions] = views;
    summary!.dispatch({ changes: { from: summary!.state.doc.length, insert: " typed" } });
    questions!.dispatch({ changes: { from: 0, insert: "- [ ] New question\n" } });
    // Reading progress / highlight saves reload the paper detail with the last
    // saved note; that must not replace what the user has typed since.
    setNote((n) => ({ ...n, headline: "Retitled" }));
    await Promise.resolve();
    await Promise.resolve();
    expect(summary!.state.doc.toString()).toBe("Old summary typed");
    expect(questions!.state.doc.toString()).toBe("- [ ] New question\n- [ ] Open?");
  });

  it("is editable in a normal project and read-only for a LaTeX project", () => {
    const editable = renderEditor();
    for (const v of editable.views) {
      expect(v.state.readOnly).toBe(false);
      expect(v.contentDOM.getAttribute("contenteditable")).toBe("true");
    }
    expect(editable.container.querySelector('[aria-label="Format"]')).not.toBeNull();
    editable.unmount();

    const readOnly = renderEditor({ readOnly: true });
    for (const v of readOnly.views) {
      expect(v.state.readOnly).toBe(true);
      expect(v.contentDOM.getAttribute("contenteditable")).toBe("false");
    }
    expect(readOnly.container.querySelector('[aria-label="Format"]')).toBeNull();
  });
});

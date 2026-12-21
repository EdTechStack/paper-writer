import { ChangeSet, EditorState, Text } from "@codemirror/state";
import type { DocChange, DocSnapshot, Result } from "~/ipc/client";
import { applyChanges, diffText } from "../diff";
import { DocSync, toDocChanges } from "../docSync";

/** A fake DocumentStore: authoritative text + rev, applies batches like Rust does. */
class FakeServer {
  text: string;
  rev = 1;
  calls: Array<{ base: number; changes: DocChange[] }> = [];
  hold: Array<() => void> = [];
  manual = false;
  constructor(text: string) {
    this.text = text;
  }
  edit = (base: number, changes: DocChange[]): Promise<Result<number>> => {
    this.calls.push({ base, changes });
    const run = (): Result<number> => {
      if (base !== this.rev) return { ok: false, error: { kind: "Conflict", message: "stale", detail: null } };
      this.text = applyChanges(this.text, changes);
      this.rev++;
      return { ok: true, data: this.rev };
    };
    if (!this.manual) return Promise.resolve(run());
    return new Promise((r) => this.hold.push(() => r(run())));
  };
  open = (): Promise<Result<DocSnapshot>> =>
    Promise.resolve({ ok: true, data: { path: "a.typ", text: this.text, rev: this.rev, dirty: true, conflict: false } });
  /** Rust-originated edit (front matter form): returns the doc://patched payload. */
  patch(changes: DocChange[]) {
    const base = this.rev;
    this.text = applyChanges(this.text, changes);
    this.rev++;
    return { base_rev: base, rev: this.rev, changes };
  }
  release() {
    for (const f of this.hold.splice(0)) f();
  }
}

/** Editor stand-in: a CodeMirror state receiving local and remote changes. */
function setup(initial: string) {
  const server = new FakeServer(initial);
  let state = EditorState.create({ doc: initial });
  const frames: Array<() => void> = [];
  const kinds: string[] = [];
  const sync = new DocSync({ text: initial, rev: 1, dirty: false }, server, {
    applyRemote: (cs, kind) => {
      kinds.push(kind);
      state = state.update({ changes: cs }).state;
    },
    schedule: (fn) => frames.push(fn),
  });
  const type = (from: number, to: number, insert: string) => {
    const tr = state.update({ changes: { from, to, insert } });
    state = tr.state;
    sync.local(tr.changes);
  };
  const frame = async () => {
    for (const f of frames.splice(0)) f();
    await new Promise((r) => setTimeout(r, 0));
  };
  return { server, sync, type, frame, frames, kinds, text: () => state.doc.toString() };
}

describe("DocSync", () => {
  it("batches all changes of a frame into one doc_edit with base_rev", async () => {
    const t = setup("hello world");
    t.type(5, 5, ",");
    t.type(12, 12, "!");
    t.type(0, 0, "> ");
    expect(t.server.calls).toHaveLength(0); // never sent on the input path
    expect(t.frames).toHaveLength(1); // one scheduled flush per frame
    await t.frame();
    expect(t.server.calls).toHaveLength(1);
    expect(t.server.calls[0]!.base).toBe(1);
    expect(t.server.text).toBe("> hello, world!");
    expect(t.sync.rev).toBe(2);
    expect(t.sync.isDirty()).toBe(true);
  });

  it("keeps one batch in flight and composes what is typed meanwhile", async () => {
    const t = setup("abc");
    t.server.manual = true;
    t.type(3, 3, "d");
    await t.frame();
    t.type(4, 4, "e");
    t.type(5, 5, "f");
    await t.frame(); // in flight: nothing new is sent
    expect(t.server.calls).toHaveLength(1);
    t.server.release();
    await new Promise((r) => setTimeout(r, 0));
    await t.frame();
    expect(t.server.calls).toHaveLength(2);
    expect(t.server.calls[1]!.base).toBe(2);
    t.server.release();
    await new Promise((r) => setTimeout(r, 0));
    expect(t.server.text).toBe("abcdef");
    expect(t.text()).toBe("abcdef");
  });

  it("applies doc://patched over unsent local edits without losing either", async () => {
    const t = setup("Title: Old\nBody");
    t.type(15, 15, " text"); // local, not sent yet
    const p = t.server.patch([{ from: 7, to: 10, insert: "New" }]);
    t.sync.patched(p);
    expect(t.text()).toBe("Title: New\nBody text");
    expect(t.kinds).toEqual(["patch"]);
    await t.frame();
    expect(t.server.text).toBe("Title: New\nBody text");
    expect(t.server.calls[0]!.base).toBe(p.rev);
  });

  it("re-syncs via doc_open on Conflict, keeping the selection-mapped local edit", async () => {
    const t = setup("one two");
    t.server.manual = true;
    t.type(7, 7, " three");
    await t.frame();
    // Rust changed the buffer while our batch was in flight (event lost/reordered).
    t.server.text = "ONE two";
    t.server.rev = 5;
    t.server.release();
    await new Promise((r) => setTimeout(r, 0));
    await new Promise((r) => setTimeout(r, 0));
    expect(t.kinds).toContain("resync");
    expect(t.text()).toBe("ONE two three");
    t.server.manual = false;
    await t.frame();
    await new Promise((r) => setTimeout(r, 0));
    expect(t.server.text).toBe("ONE two three");
    expect(t.sync.rev).toBe(6);
  });

  it("silent external reload keeps unacknowledged typing on top", async () => {
    const t = setup("a\nb\nc\n");
    t.type(6, 6, "d\n");
    await t.sync.resync({ path: "a.typ", text: "A\nb\nc\n", rev: 9, dirty: false, conflict: false });
    expect(t.text()).toBe("A\nb\nc\nd\n");
  });

  it("reset (conflict bar › Reload) drops local changes", () => {
    const t = setup("mine");
    t.type(4, 4, "!");
    t.sync.reset({ path: "a.typ", text: "disk", rev: 3, dirty: false, conflict: false });
    expect(t.text()).toBe("disk");
    expect(t.sync.isDirty()).toBe(false);
  });

  it("clears dirty on doc://saved for the acknowledged rev only", async () => {
    const t = setup("x");
    t.type(1, 1, "y");
    await t.frame();
    t.type(2, 2, "z");
    t.sync.saved(2);
    expect(t.sync.isDirty()).toBe(true); // "z" not sent yet
    await t.frame();
    t.sync.saved(3);
    expect(t.sync.isDirty()).toBe(false);
  });

  it("converts change sets to pre-batch positions", () => {
    const doc = Text.of(["abcdef"]);
    const cs = ChangeSet.of(
      [
        { from: 1, to: 2, insert: "X" },
        { from: 4, insert: "YY" },
      ],
      doc.length,
    );
    expect(toDocChanges(cs)).toEqual([
      { from: 1, to: 2, insert: "X" },
      { from: 4, to: 4, insert: "YY" },
    ]);
  });
});

describe("diffText", () => {
  const cases: Array<[string, string]> = [
    ["", "abc"],
    ["abc", ""],
    ["line 1\nline 2\nline 3\n", "line 1\nline two\nline 3\n"],
    ["a\nb\nc\nd\ne\n", "a\nX\nc\nd\nY\ne\n"],
    ["same", "same"],
    ["emoji 😀 here", "emoji 😃 here"],
  ];
  it.each(cases)("round-trips %j → %j", (a, b) => {
    expect(applyChanges(a, diffText(a, b))).toBe(b);
  });
  it("keeps separate edits separate (cursor between them maps)", () => {
    const changes = diffText("a\nb\nc\nd\ne\n", "a\nX\nc\nd\nY\ne\n");
    expect(changes.length).toBe(2);
  });
});

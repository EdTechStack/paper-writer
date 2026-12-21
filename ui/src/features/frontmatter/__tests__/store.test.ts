import { createRoot } from "solid-js";
import type { FieldValue, FrontMatterForm, FrontMatterUpdate } from "~/ipc/client";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { withFieldValue, withRows } from "../model";
import { createFrontMatterStore, type FrontMatterStore } from "../store";
import { munsterForm } from "./fixtures";

const tick = (ms = 0) => new Promise<void>((r) => setTimeout(r, ms));

/** A fake `template.typ` backend: applies writes, bumps rev, optional latency/failure. */
function backend(opts: { latency?: number; fail?: (cmd: string) => boolean } = {}) {
  let server = munsterForm();
  const calls: { cmd: string; args: Record<string, unknown> }[] = [];
  const respond = async (cmd: string, args: Record<string, unknown>, apply: (f: FrontMatterForm) => FrontMatterForm) => {
    calls.push({ cmd, args });
    await tick(opts.latency ?? 0);
    if (opts.fail?.(cmd)) throw { kind: "Invalid", message: "nope", detail: null };
    server = { ...apply(server), rev: server.rev + 1 };
    return server;
  };
  mockCommands({
    frontmatter_get: async () => {
      calls.push({ cmd: "frontmatter_get", args: {} });
      return server;
    },
    frontmatter_set_field: (a) => respond("frontmatter_set_field", a, (f) => withFieldValue(f, a.key as string, a.value as FieldValue)),
    frontmatter_set_front_matter: (a) =>
      respond("frontmatter_set_front_matter", a, (f) =>
        withRows(
          f,
          (a.rows as FrontMatterUpdate[]).map((u) => ({ ...f.front_matter.find((r) => r.key === u.key)!, enabled: u.enabled })),
        ),
      ),
  });
  return {
    calls,
    get server() {
      return server;
    },
    set server(f: FrontMatterForm) {
      server = f;
    },
  };
}

function withStore(run: (s: FrontMatterStore) => Promise<void>, opts?: { debounceMs?: number; refetchMs?: number }) {
  return createRoot(async (dispose) => {
    const s = createFrontMatterStore("p1", { debounceMs: 30, refetchMs: 10, ...opts });
    try {
      await run(s);
    } finally {
      dispose();
    }
  });
}

const title = (s: FrontMatterStore) => {
  const v = s.form()?.fields.find((f) => f.key === "title")?.value;
  return v?.kind === "text" ? v.value : null;
};

afterEach(() => clearMocks());

describe("front matter store", () => {
  it("shows every keystroke at once and writes once after the debounce", async () => {
    const b = backend();
    await withStore(async (s) => {
      await s.load();
      for (const v of ["W", "Wh", "Whe", "When"]) s.input("title", { kind: "text", value: v });
      expect(title(s)).toBe("When");
      expect(b.calls.filter((c) => c.cmd === "frontmatter_set_field")).toHaveLength(0);
      await tick(60);
      await s.idle();
      const writes = b.calls.filter((c) => c.cmd === "frontmatter_set_field");
      expect(writes).toHaveLength(1);
      expect(writes[0]!.args).toMatchObject({ key: "title", value: { kind: "text", value: "When" } });
      expect(title(s)).toBe("When");
      expect(s.busy()).toBe(false);
    });
  });

  it("never loses keystrokes typed while a write is in flight", async () => {
    const b = backend({ latency: 40 });
    await withStore(async (s) => {
      await s.load();
      s.input("title", { kind: "text", value: "Adaptive" });
      await tick(35); // debounce fired, write in flight
      s.input("title", { kind: "text", value: "Adaptive Retrieval" });
      await tick(20); // first response lands with the older text…
      expect(title(s)).toBe("Adaptive Retrieval"); // …but the field keeps the newer one
      await tick(80);
      await s.idle();
      expect(title(s)).toBe("Adaptive Retrieval");
      expect(b.server.fields[0]!.value).toEqual({ kind: "text", value: "Adaptive Retrieval" });
    });
  });

  it("flushes a pending text write on blur", async () => {
    const b = backend();
    await withStore(
      async (s) => {
        await s.load();
        s.input("author", { kind: "text", value: "Lena H." });
        await s.flush("author");
        expect(b.calls.at(-1)).toMatchObject({ cmd: "frontmatter_set_field", args: { key: "author" } });
      },
      { debounceMs: 10_000 },
    );
  });

  it("applies toggles optimistically and rolls back a failed write", async () => {
    backend({ latency: 20, fail: (cmd) => cmd === "frontmatter_set_front_matter" });
    await withStore(async (s) => {
      await s.load();
      const rows = s.form()!.front_matter.map((r) => (r.key === "list-of-tables" ? { ...r, enabled: true } : r));
      const p = s.setRows(rows);
      expect(s.form()!.front_matter.find((r) => r.key === "list-of-tables")!.enabled).toBe(true);
      await p;
      expect(s.form()!.front_matter.find((r) => r.key === "list-of-tables")!.enabled).toBe(false);
    });
  });

  it("serializes writes so an older response never reverts a newer optimistic change", async () => {
    const b = backend({ latency: 15 });
    await withStore(async (s) => {
      await s.load();
      s.input("title", { kind: "text", value: "New title" });
      await s.flush("title"); // write 1 queued
      const rows = s.form()!.front_matter.map((r) => (r.key === "acknowledgements" ? { ...r, enabled: false } : r));
      const order = s.setRows(rows); // write 2, optimistic
      expect(s.form()!.front_matter.find((r) => r.key === "acknowledgements")!.enabled).toBe(false);
      await order;
      await s.idle();
      expect(b.calls.map((c) => c.cmd)).toEqual(["frontmatter_get", "frontmatter_set_field", "frontmatter_set_front_matter"]);
      expect(s.form()!.front_matter.find((r) => r.key === "acknowledgements")!.enabled).toBe(false);
      expect(title(s)).toBe("New title");
    });
  });

  it("refetches Typst-mode edits, but not while a write is pending", async () => {
    const b = backend();
    await withStore(async (s) => {
      await s.load();
      s.input("title", { kind: "text", value: "Typing" });
      s.refetch();
      await tick(20);
      expect(b.calls.filter((c) => c.cmd === "frontmatter_get")).toHaveLength(1);
      await tick(40);
      await s.idle();
      // Edit in the Typst editor → next refetch picks it up.
      b.server = { ...withFieldValue(b.server, "author", { kind: "text", value: "From Typst" }), rev: b.server.rev + 1 };
      s.refetch();
      await tick(30);
      expect(s.form()!.fields.find((f) => f.key === "author")!.value).toEqual({ kind: "text", value: "From Typst" });
    });
  });

  it("freezes on a parse error and ignores responses older than what it shows", async () => {
    const b = backend();
    await withStore(async (s) => {
      await s.load();
      expect(s.frozen()).toBe(false);
      b.server = { ...b.server, rev: 5, parse_error: { message: "unclosed delimiter", line: 12 } };
      await s.load();
      expect(s.frozen()).toBe(true);
      b.server = { ...b.server, rev: 3, parse_error: null };
      await s.load();
      expect(s.frozen()).toBe(true);
    });
  });
});

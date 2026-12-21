/**
 * Title & Front Matter state (04A). One store per mounted view.
 *
 * Display state = last server form (`frontmatter_*` result) with the pending
 * optimistic patches applied on top. Every write goes through one serialized
 * queue (they all edit `template.typ`), each response replaces the server form,
 * and a patch is dropped once its write landed. So:
 *  - typing never loses keystrokes: a text field's patch holds the latest
 *    input until the write carrying exactly that text returns;
 *  - an older response never visually reverts a newer optimistic change;
 *  - a failed write just drops its patch (rollback) and reports inline.
 *
 * Typst mode edits arrive through `engine://compiled` / `doc://patched`:
 * `refetch()` (debounced) reads the form again when no write is in flight.
 */
import { batch, createMemo, createSignal, type Accessor } from "solid-js";
import { createStore, reconcile } from "solid-js/store";
import { toast } from "~/components/Toast";
import { t } from "~/i18n";
import { call, commands, type AppError, type FieldValue, type FrontMatterForm, type FrontMatterRow, type LatexSpec, type Result } from "~/ipc/client";
import { optimistic } from "~/lib/optimistic";
import { toUpdates, withFieldValue, withRows, withTypography } from "./model";

export const TEXT_DEBOUNCE_MS = 180;
export const REFETCH_DEBOUNCE_MS = 120;

type Patch = { id: number; key: string; apply: (f: FrontMatterForm) => FrontMatterForm; value?: string };

export type FrontMatterStore = {
  /** Display form (server + pending patches); `null` while loading. */
  form: Accessor<FrontMatterForm | null>;
  loadError: Accessor<AppError | null>;
  /** A write is queued or in flight. */
  busy: Accessor<boolean>;
  /** `template.typ` doesn't parse: controls are disabled. */
  frozen: Accessor<boolean>;
  load: () => Promise<void>;
  /** Debounced refetch (Typst mode edits, compile events). */
  refetch: () => void;
  /** Text input: shown at once, written after `TEXT_DEBOUNCE_MS` of quiet. */
  input: (key: string, value: FieldValue) => void;
  /** Write a pending text input now (blur, unmount). */
  flush: (key?: string) => Promise<void>;
  /** Select / date: optimistic + immediate write. */
  setField: (key: string, value: FieldValue) => Promise<void>;
  setRows: (rows: FrontMatterRow[]) => Promise<void>;
  setTypography: (t: { body_font?: string; body_size?: number; citation_style?: string }) => Promise<void>;
  setCompiler: (spec: LatexSpec, version: string) => Promise<void>;
  setLogo: (source: string) => Promise<void>;
  /** Resolves once every queued write finished (tests, unmount). */
  idle: () => Promise<void>;
  dispose: () => void;
};

export function createFrontMatterStore(projectId: string, opts: { debounceMs?: number; refetchMs?: number } = {}): FrontMatterStore {
  const debounceMs = opts.debounceMs ?? TEXT_DEBOUNCE_MS;
  const refetchMs = opts.refetchMs ?? REFETCH_DEBOUNCE_MS;

  const [server, setServer] = createStore<{ form: FrontMatterForm | null }>({ form: null });
  const [patches, setPatches] = createSignal<Patch[]>([]);
  const [loadError, setLoadError] = createSignal<AppError | null>(null);
  const [queued, setQueued] = createSignal(0);
  let seq = 0;
  let chain: Promise<unknown> = Promise.resolve();
  const timers = new Map<string, ReturnType<typeof setTimeout>>();
  let refetchTimer: ReturnType<typeof setTimeout> | undefined;
  let disposed = false;

  const form = createMemo(() => {
    const f = server.form;
    if (!f) return null;
    return patches().reduce((acc, p) => p.apply(acc), f as FrontMatterForm);
  });

  const accept = (f: FrontMatterForm) => {
    const cur = server.form;
    if (cur && f.rev < cur.rev) return;
    // `reconcile` keeps row/field identity by key, so DOM nodes (focus, toggles) survive.
    setServer("form", reconcile(f, { key: "key", merge: true }));
  };

  const report = (e: AppError) => {
    toast.show({ title: t("frontmatter.writeFailed"), meta: e.message, tone: "error" });
  };

  /** Serialize all writes; each response becomes the new server form. */
  const enqueue = <T>(run: () => Promise<Result<T>>): Promise<Result<T>> => {
    setQueued((n) => n + 1);
    const p = chain.then(run).finally(() => setQueued((n) => n - 1));
    chain = p.catch(() => undefined);
    return p;
  };

  const addPatch = (key: string, apply: Patch["apply"], value?: string, replace = false) => {
    const id = ++seq;
    setPatches((list) => [...(replace ? list.filter((p) => p.key !== key) : list), { id, key, apply, value }]);
    return id;
  };
  const dropPatch = (id: number) => setPatches((list) => list.filter((p) => p.id !== id));

  /** Optimistic write: patch now, queue the command, drop the patch when it lands (or failed: rollback). */
  const write = async (key: string, apply: Patch["apply"], run: () => Promise<Result<FrontMatterForm>>) => {
    let id = 0;
    const r = await optimistic(
      () => {
        id = addPatch(key, apply);
        return () => dropPatch(id);
      },
      () => enqueue(run),
      report,
    );
    if (r.ok)
      batch(() => {
        accept(r.data);
        dropPatch(id);
      });
  };

  const load = async () => {
    const r = await call(commands.frontmatterGet(projectId));
    if (disposed) return;
    if (r.ok) {
      setLoadError(null);
      accept(r.data);
    } else if (!server.form) setLoadError(r.error);
  };

  const refetch = () => {
    clearTimeout(refetchTimer);
    refetchTimer = setTimeout(() => {
      // A write in flight returns a fresher form anyway; try again after it.
      if (queued() > 0 || timers.size > 0) return refetch();
      void load();
    }, refetchMs);
  };

  const sendText = async (key: string) => {
    timers.delete(key);
    const p = patches().find((x) => x.key === `field:${key}`);
    if (!p || p.value === undefined) return;
    const value = JSON.parse(p.value) as FieldValue;
    const r = await enqueue(() => call(commands.frontmatterSetField(projectId, key, value)));
    batch(() => {
      if (r.ok) accept(r.data);
      else report(r.error);
      // Keep the patch if the user kept typing (a newer value is pending).
      setPatches((list) => list.filter((x) => !(x.key === `field:${key}` && x.value === p.value)));
    });
  };

  const input = (key: string, value: FieldValue) => {
    addPatch(`field:${key}`, (f) => withFieldValue(f, key, value), JSON.stringify(value), true);
    clearTimeout(timers.get(key));
    timers.set(
      key,
      setTimeout(() => void sendText(key), debounceMs),
    );
  };

  const flush = async (key?: string) => {
    const keys = key ? (timers.has(key) ? [key] : []) : [...timers.keys()];
    await Promise.all(
      keys.map((k) => {
        clearTimeout(timers.get(k));
        return sendText(k);
      }),
    );
  };

  return {
    form,
    loadError,
    busy: () => queued() > 0 || patches().length > 0,
    frozen: () => !!server.form?.parse_error,
    load,
    refetch,
    input,
    flush,
    setField: (key, value) =>
      write(
        `field:${key}`,
        (f) => withFieldValue(f, key, value),
        () => call(commands.frontmatterSetField(projectId, key, value)),
      ),
    setRows: (rows) => {
      const updates = toUpdates(rows);
      return write(
        "front-matter",
        (f) => withRows(f, rows),
        () => call(commands.frontmatterSetFrontMatter(projectId, updates)),
      );
    },
    setTypography: (t) =>
      write(
        "typography",
        (f) => withTypography(f, t),
        () => call(commands.frontmatterSetTypography(projectId, t.body_font ?? null, t.body_size ?? null, t.citation_style ?? null)),
      ),
    setCompiler: (spec, version) =>
      write(
        "compiler",
        (f) => (f.latex ? { ...f, latex: { ...f.latex, spec, version } } : f),
        () => call(commands.frontmatterSetCompiler(projectId, spec, version)),
      ),
    setLogo: async (source) => {
      const r = await enqueue(() => call(commands.frontmatterSetLogo(projectId, source)));
      if (r.ok) accept(r.data);
      else report(r.error);
    },
    idle: async () => {
      await flush();
      while (queued() > 0) await chain;
    },
    dispose: () => {
      disposed = true;
      clearTimeout(refetchTimer);
      void flush();
    },
  };
}

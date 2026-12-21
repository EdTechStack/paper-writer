/**
 * Editor ⇄ DocumentStore synchronisation for one open file (Issue 2 §2.1).
 *
 * The editor never waits for IPC: local changes are composed into `pending`
 * and sent as one `doc_edit` batch per animation frame. At most one batch is
 * in flight (Tauri commands may run out of order), the next one is composed
 * meanwhile.
 *
 * `shadow` is the text the server has at `rev`. Remote changes (`doc://patched`,
 * external reloads, `Conflict` re-syncs) are rebased over the local,
 * unacknowledged changes the way CodeMirror's collab extension does it:
 * `remote' = remote.map(local)` goes into the editor, `local' = local.map(remote, true)`
 * is what we still have to send. Nothing the user typed is ever lost.
 *
 * Line breaks: CodeMirror counts every line break as one position; Typst
 * sources are LF. (A CRLF file would be normalised to LF on its first save.)
 */
import { ChangeSet, Text } from "@codemirror/state";
import type { AppError, DocChange, DocSnapshot, Result } from "~/ipc/client";
import { diffText } from "./diff";

export type SyncTransport = {
  edit: (baseRev: number, changes: DocChange[]) => Promise<Result<number>>;
  open: () => Promise<Result<DocSnapshot>>;
};

export type RemoteKind = "patch" | "resync" | "reset";

export type SyncHooks = {
  /** Apply a change set to the local document (editor view or cached state). */
  applyRemote: (changes: ChangeSet, kind: RemoteKind) => void;
  onDirty?: (dirty: boolean) => void;
  onError?: (error: AppError | null) => void;
  /** Frame scheduler (tests inject a synchronous/manual one). */
  schedule?: (fn: () => void) => void;
};

export type PatchEvent = { base_rev: number; rev: number; changes: DocChange[] };

export function textOf(s: string): Text {
  return Text.of(s.split("\n"));
}

/** CodeMirror change set → IPC `DocChange[]` (positions in the pre-batch document). */
export function toDocChanges(cs: ChangeSet): DocChange[] {
  const out: DocChange[] = [];
  cs.iterChanges((fromA, toA, _fromB, _toB, inserted) => {
    out.push({ from: fromA, to: toA, insert: inserted.toString() });
  });
  return out;
}

export function fromDocChanges(changes: readonly DocChange[], length: number): ChangeSet {
  return ChangeSet.of(
    changes.map((c) => ({ from: c.from, to: c.to, insert: c.insert })),
    length,
  );
}

export function diffChangeSet(from: string, to: string): ChangeSet {
  return ChangeSet.of(diffText(from, to), from.length);
}

const frame = (fn: () => void) => {
  if (typeof requestAnimationFrame === "undefined") {
    setTimeout(fn, 16);
    return;
  }
  // WebKit pauses rAF while the window is hidden: fall back after 100 ms.
  let done = false;
  const run = () => {
    if (done) return;
    done = true;
    fn();
  };
  requestAnimationFrame(run);
  setTimeout(run, 100);
};

const RETRY_MS = 1000;

export class DocSync {
  rev: number;
  shadow: Text;
  /** Batch sent, not yet acknowledged (against `shadow`). */
  private inflight: ChangeSet | null = null;
  /** Composed local changes not sent yet (against `shadow` ∘ `inflight`). */
  private pending: ChangeSet | null = null;
  private queued: PatchEvent[] = [];
  private needsResync = false;
  private resyncing = false;
  private scheduled = false;
  private retryTimer: ReturnType<typeof setTimeout> | null = null;
  private waiters: Array<() => void> = [];
  private disposed = false;
  private dirty: boolean;

  constructor(
    snapshot: Pick<DocSnapshot, "text" | "rev" | "dirty">,
    private readonly transport: SyncTransport,
    private readonly hooks: SyncHooks,
  ) {
    this.rev = snapshot.rev;
    this.shadow = textOf(snapshot.text);
    this.dirty = snapshot.dirty;
  }

  /** Local text = shadow + everything not acknowledged yet. */
  localText(): Text {
    let t = this.shadow;
    if (this.inflight) t = this.inflight.apply(t);
    if (this.pending) t = this.pending.apply(t);
    return t;
  }

  /** Nothing waiting to be sent or acknowledged. */
  get settled(): boolean {
    return !this.inflight && !this.pending && !this.resyncing && !this.needsResync;
  }

  isDirty(): boolean {
    return this.dirty;
  }

  private setDirty(d: boolean) {
    if (this.dirty === d) return;
    this.dirty = d;
    this.hooks.onDirty?.(d);
  }

  /** A local editor transaction changed the document. Never blocks. */
  local(changes: ChangeSet) {
    if (changes.empty || this.disposed) return;
    this.pending = this.pending ? this.pending.compose(changes) : changes;
    this.setDirty(true);
    this.scheduleFlush();
  }

  private scheduleFlush() {
    if (this.scheduled || this.disposed) return;
    this.scheduled = true;
    (this.hooks.schedule ?? frame)(() => {
      this.scheduled = false;
      void this.flush();
    });
  }

  /** Send the pending batch now (if nothing is in flight). */
  async flush(): Promise<void> {
    if (this.disposed || this.inflight || this.resyncing) return;
    if (this.needsResync) return this.resync();
    if (!this.pending) return this.settle();
    if (this.retryTimer) {
      clearTimeout(this.retryTimer);
      this.retryTimer = null;
    }
    const batch = this.pending;
    this.pending = null;
    this.inflight = batch;
    const r = await this.transport.edit(this.rev, toDocChanges(batch));
    this.inflight = null;
    if (r.ok) {
      this.shadow = batch.apply(this.shadow);
      this.rev = r.data;
      this.hooks.onError?.(null);
    } else {
      // Not applied: put it back in front of whatever was typed meanwhile.
      this.pending = this.pending ? batch.compose(this.pending) : batch;
      if (r.error.kind === "Conflict") this.needsResync = true;
      else {
        this.hooks.onError?.(r.error);
        this.retryTimer = setTimeout(() => {
          this.retryTimer = null;
          void this.flush();
        }, RETRY_MS);
        return;
      }
    }
    this.drainQueued();
    if (this.needsResync) return this.resync();
    if (this.pending) this.scheduleFlush();
    else this.settle();
  }

  /** `doc://patched` for this file. */
  patched(e: PatchEvent) {
    if (this.disposed || e.rev <= this.rev) return;
    if (this.inflight || this.resyncing) {
      this.queued.push(e);
      return;
    }
    this.applyPatch(e);
    if (this.needsResync) void this.resync();
  }

  private drainQueued() {
    const q = this.queued;
    this.queued = [];
    for (const e of q) if (e.rev > this.rev) this.applyPatch(e);
  }

  private applyPatch(e: PatchEvent) {
    if (e.base_rev !== this.rev) {
      this.needsResync = true;
      return;
    }
    let remote: ChangeSet;
    try {
      remote = fromDocChanges(e.changes, this.shadow.length);
    } catch {
      this.needsResync = true;
      return;
    }
    this.rebase(remote, "patch");
    this.shadow = remote.apply(this.shadow);
    this.rev = e.rev;
  }

  /** Apply server-side `remote` (against `shadow`) to the local document; keep local changes. */
  private rebase(remote: ChangeSet, kind: RemoteKind) {
    const local = this.pending;
    if (local) {
      this.pending = local.map(remote, true);
      this.hooks.applyRemote(remote.map(local), kind);
    } else {
      this.hooks.applyRemote(remote, kind);
    }
  }

  /**
   * Re-sync with the server text (from `doc_open`, or a snapshot pushed by
   * `doc://external`), keeping unacknowledged local changes on top.
   */
  async resync(snapshot?: DocSnapshot): Promise<void> {
    if (this.disposed) return;
    if (this.inflight || this.resyncing) {
      this.needsResync = true;
      return;
    }
    this.needsResync = false;
    this.resyncing = true;
    let snap = snapshot;
    if (!snap) {
      const r = await this.transport.open();
      if (!r.ok) {
        this.resyncing = false;
        this.needsResync = true;
        this.hooks.onError?.(r.error);
        this.retryTimer ??= setTimeout(() => {
          this.retryTimer = null;
          void this.flush();
        }, RETRY_MS);
        return;
      }
      snap = r.data;
    }
    this.resyncing = false;
    if (this.disposed) return;
    if (snap.rev >= this.rev || snapshot) {
      const remote = diffChangeSet(this.shadow.toString(), snap.text);
      this.rebase(remote, "resync");
      this.shadow = textOf(snap.text);
      this.rev = snap.rev;
    }
    this.queued = this.queued.filter((e) => e.rev > this.rev);
    this.drainQueued();
    if (!this.pending) this.setDirty(snap.dirty);
    if (this.needsResync) return this.resync();
    if (this.pending) this.scheduleFlush();
    else this.settle();
  }

  /** Replace everything local with `snapshot` (conflict bar › Reload). */
  reset(snapshot: DocSnapshot) {
    const local = this.localText().toString();
    this.pending = null;
    this.queued = [];
    this.hooks.applyRemote(diffChangeSet(local, snapshot.text), "reset");
    this.shadow = textOf(snapshot.text);
    this.rev = snapshot.rev;
    this.setDirty(snapshot.dirty);
    this.settle();
  }

  /** `doc://saved`: the buffer up to `rev` is on disk. */
  saved(rev: number) {
    if (rev >= this.rev && !this.inflight && !this.pending) this.setDirty(false);
  }

  /** Resolves once every local change has been acknowledged by Rust. */
  async idle(): Promise<void> {
    if (this.pending && !this.inflight && !this.resyncing) void this.flush();
    if (this.settled || this.disposed) return;
    await new Promise<void>((r) => this.waiters.push(r));
    if (!this.settled && !this.disposed) return this.idle();
  }

  private settle() {
    if (!this.settled) return;
    const w = this.waiters;
    this.waiters = [];
    for (const r of w) r();
  }

  dispose() {
    this.disposed = true;
    if (this.retryTimer) clearTimeout(this.retryTimer);
    const w = this.waiters;
    this.waiters = [];
    for (const r of w) r();
  }
}

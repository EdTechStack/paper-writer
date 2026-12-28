/**
 * Writing session store (Issue 2 contract, owned by the lead; extend, don't
 * replace). One per open project: the `write_open` result plus mirrors of the
 * engine events. Manuscript, Preview, Document Settings and Export all read from here.
 *
 *   const s = writeSession(projectId);        // starts write_open on first use
 *   s.compile()?.pages; s.status(); s.diagnostics();
 *
 * Conventions (see `crates/app/src/commands/write.rs`): project-relative paths,
 * UTF-16 offsets, 0-based pages, hex page hashes.
 */
import { createRoot, createSignal, type Accessor } from "solid-js";
import { schemeUrl } from "~/ipc/scheme";
import {
  call,
  commands,
  events,
  inTauri,
  type AppError,
  type CompileEvent,
  type DiagnosticDto,
  type EngineState,
  type PackageProgressEvent,
  type ProjectWarningsEvent,
  type WriteSession as WriteSessionDto,
} from "~/ipc/client";

export type WriteSessionStore = {
  projectId: string;
  /** `write_open` result (`undefined` while loading). */
  info: Accessor<WriteSessionDto | undefined>;
  error: Accessor<AppError | null>;
  /** Latest `engine://compiled` for this project (compiler diagnostics only). */
  compile: Accessor<CompileEvent | null>;
  /** Latest `engine://project-warnings` for this project (empty fields). */
  projectWarnings?: Accessor<DiagnosticDto[]>;
  status: Accessor<EngineState>;
  /** Package downloads in progress (status bar). */
  packages: Accessor<PackageProgressEvent[]>;
  /** Compiler diagnostics joined with project warnings. */
  diagnostics: Accessor<DiagnosticDto[]>;
  /** Re-run `write_open` (after installing the engine, pinning a version…). */
  reload: () => Promise<void>;
};

const sessions = new Map<string, WriteSessionStore>();

/** Twitter-style "N min ago" is computed by consumers from `compile().built_at` + `now()`. */
export function writeSession(projectId: string): WriteSessionStore {
  let s = sessions.get(projectId);
  if (!s) {
    s = createRoot(() => create(projectId));
    sessions.set(projectId, s);
  }
  return s;
}

/**
 * Read-only follower for another window (Issue 2b §B5, the preview window): the
 * same store, but it never calls `write_open`/`write_close` (the main window owns
 * the session). It subscribes to the engine events and asks for one build
 * (`engine_compile`) so the latest pages arrive without waiting for an edit.
 * Later `writeSession(projectId)` calls in this window return the follower.
 */
export function followWriteSession(projectId: string): WriteSessionStore {
  let s = sessions.get(projectId);
  if (!s) {
    s = createRoot(() => create(projectId, true));
    sessions.set(projectId, s);
  }
  return s;
}

/** The project's engine session if it is already open (no `write_open`). */
export function peekWriteSession(projectId: string): WriteSessionStore | undefined {
  return sessions.get(projectId);
}

/** Leave the project: flush + stop its engine. */
export async function closeWriteSession(projectId: string) {
  if (!sessions.delete(projectId)) return;
  await call(commands.writeClose(projectId));
}

/** Tests: inject a session without IPC. */
export function setWriteSessionForTests(projectId: string, store: WriteSessionStore | null) {
  if (store) sessions.set(projectId, store);
  else sessions.delete(projectId);
}

function create(projectId: string, follow = false): WriteSessionStore {
  const [info, setInfo] = createSignal<WriteSessionDto>();
  const [error, setError] = createSignal<AppError | null>(null);
  const [compile, setCompile] = createSignal<CompileEvent | null>(null);
  const [projectWarnings, setProjectWarnings] = createSignal<DiagnosticDto[]>([]);
  const [status, setStatus] = createSignal<EngineState>("starting");
  const [packages, setPackages] = createSignal<PackageProgressEvent[]>([]);
  let warningsSeq = -1;

  const applyCompile = (e: CompileEvent) => {
    const prev = compile();
    // Results arrive in order, but never let an older rev replace a newer one.
    if (prev && e.rev < prev.rev) return;
    setCompile(e);
  };
  const applyProjectWarnings = (e: ProjectWarningsEvent) => {
    if (e.seq < warningsSeq) return;
    warningsSeq = e.seq;
    setProjectWarnings(e.warnings);
  };

  if (inTauri) {
    void events.engineCompiled.listen((e) => {
      if (e.payload.project_id === projectId) applyCompile(e.payload);
    });
    void events.engineProjectWarnings.listen((e) => {
      if (e.payload.project_id === projectId) applyProjectWarnings(e.payload);
    });
    void events.engineStatus.listen((e) => {
      if (e.payload.project_id === projectId) setStatus(e.payload.state);
    });
    void events.enginePackageProgress.listen((e) => {
      const p = e.payload;
      if (p.project_id !== projectId) return;
      setPackages((list) => [...list.filter((x) => x.spec !== p.spec), ...(p.done ? [] : [p])]);
    });
  }

  const reload = async () => {
    if (follow) {
      const r = await call(commands.engineCompile(projectId));
      setError(r.ok ? null : r.error);
      return;
    }
    const r = await call(commands.writeOpen(projectId));
    if (!r.ok) {
      setError(r.error);
      return;
    }
    setError(null);
    setInfo(r.data);
    if (r.data.last_compile) applyCompile(r.data.last_compile);
    if (r.data.project_warnings) {
      warningsSeq = r.data.project_warnings_seq ?? 0;
      setProjectWarnings(r.data.project_warnings);
    }
    if (!r.data.engine_installed) setStatus("not-installed");
  };
  void reload();
  // Installing the engine completes after the session opened (first launch /
  // demo warmup): pick it up instead of staying "not installed".
  if (inTauri) {
    void events.componentsChanged.listen(() => {
      if (status() === "not-installed" || info()?.engine_installed === false) void reload();
    });
  }

  return {
    projectId,
    info,
    error,
    compile,
    projectWarnings,
    status,
    packages,
    diagnostics: () => [...(compile()?.diagnostics ?? []), ...projectWarnings()],
    reload,
  };
}

/**
 * `twpreview://` URL of a page (0-based). `png` asks for the raster rendering:
 * WebKit decodes SVG synchronously on the main thread, so the Write pane uses
 * PNG (off-main-thread decode) while zoomable views keep SVG.
 */
export function previewUrl(projectId: string, page: number, hash: string, png = false): string {
  const ext = png ? "png" : "svg";
  return schemeUrl("twpreview", `${projectId}/${page}.${ext}?h=${hash}`);
}

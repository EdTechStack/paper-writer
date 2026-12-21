/**
 * Data of the Citations view: the table page (`citations_list`) and the
 * inspector (`citations_detail`), refetched on `library://changed` (health is
 * recomputed in Rust on library and manuscript changes) and on saved `.typ` /
 * `.bib` files. A per-project version signal lets several consumers (view,
 * sidebar count) share one listener.
 */
import { createEffect, createResource, createRoot, createSignal, on, type Accessor } from "solid-js";
import {
  call,
  commands,
  events,
  inTauri,
  type CitationDetail,
  type CitationFilter,
  type CitationsPage,
  type CiteStyle,
} from "~/ipc/client";
import { setProjectNav } from "~/shell/projectNav";
import { router } from "~/shell/router";
import { clearPaperCache } from "../research/paperPopover";

const [versions, setVersions] = createSignal<Record<string, number>>({});

/** Bumps whenever citations of `projectId` may have changed. */
export function citationsVersion(projectId: string | null): number {
  return projectId ? (versions()[projectId] ?? 0) : 0;
}

export function bumpCitations(projectId: string) {
  setVersions((v) => ({ ...v, [projectId]: (v[projectId] ?? 0) + 1 }));
}

const bumpTimers = new Map<string, ReturnType<typeof setTimeout>>();

/**
 * Manuscript saves arrive after every sentence: one citation refetch per burst
 * is enough (the count and "Used in" chips cannot change per keystroke).
 */
export function scheduleCitationBump(projectId: string, delay = 500) {
  clearTimeout(bumpTimers.get(projectId));
  bumpTimers.set(
    projectId,
    setTimeout(() => {
      bumpTimers.delete(projectId);
      bumpCitations(projectId);
    }, delay),
  );
}

/** Tests: drop scheduled bumps. */
export function resetCitationTimers() {
  for (const t of bumpTimers.values()) clearTimeout(t);
  bumpTimers.clear();
}

let listening = false;
export function listenCitationEvents() {
  if (listening || !inTauri) return;
  listening = true;
  void events.libraryChanged.listen((e) => {
    clearPaperCache();
    bumpCitations(e.payload.project_id);
  });
  void events.fsChanged.listen((e) => {
    if (e.payload.paths.some((p) => /\.(typ|bib)$/i.test(p))) scheduleCitationBump(e.payload.project_id);
  });
  void events.docSaved.listen((e) => {
    if (/\.(typ|bib)$/i.test(e.payload.path)) scheduleCitationBump(e.payload.project_id);
  });
}

export const EMPTY_PAGE: CitationsPage = {
  rows: [],
  counts: { all: 0, cited: 0, uncited: 0, needs_fix: 0 },
  library_total: 0,
};

/** The table page for a project + filter + search (keeps the last page while refetching). */
export function createCitationsPage(
  projectId: Accessor<string>,
  filter: Accessor<CitationFilter>,
  search: Accessor<string>,
) {
  const [page, setPage] = createSignal<CitationsPage>(EMPTY_PAGE);
  const [loaded, setLoaded] = createSignal(false);
  const [error, setError] = createSignal<string | null>(null);
  let seq = 0;
  createEffect(
    on([projectId, filter, search, () => citationsVersion(projectId())], async ([pid, f, q]) => {
      if (!pid) return;
      const mine = ++seq;
      const r = await call(commands.citationsList(pid, f, q.trim() || null));
      if (mine !== seq) return;
      if (r.ok) {
        setPage(r.data);
        setError(null);
      } else setError(r.error.message);
      setLoaded(true);
    }),
  );
  return { page, loaded, error };
}

/** Inspector detail of the selected key in the chosen style. */
export function createCitationDetail(
  projectId: Accessor<string>,
  citekey: Accessor<string | null>,
  style: Accessor<CiteStyle>,
) {
  const [detail] = createResource(
    () => {
      const key = citekey();
      const pid = projectId();
      return key && pid ? { pid, key, style: style(), v: citationsVersion(pid) } : null;
    },
    async ({ pid, key, style: st }): Promise<CitationDetail | null> => {
      const r = await call(commands.citationsDetail(pid, key, st));
      return r.ok ? r.data : null;
    },
  );
  return detail;
}

/** Sidebar "Citations 64" (project mode): cited count of the open project. */
let navInstalled = false;
export function installCitationsNavCount() {
  if (navInstalled) return;
  navInstalled = true;
  createRoot(() => {
    const pid = () => {
      const r = router.current();
      return r.kind === "project" || r.kind === "reader" ? r.projectId : null;
    };
    createEffect(
      on([pid, () => citationsVersion(pid())], async ([p]) => {
        if (!p) return;
        const r = await call(commands.citationsList(p, "cited", null));
        if (r.ok && pid() === p) setProjectNav("counts", "citations", r.data.counts.cited);
      }),
    );
  });
}

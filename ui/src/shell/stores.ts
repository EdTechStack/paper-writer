/**
 * App stores: mirrors of Rust state (overview §6). Commands fill them, events
 * keep them fresh, mutations are optimistic (`~/lib/optimistic`).
 */
import { createSignal, untrack } from "solid-js";
import { createStore, reconcile } from "solid-js/store";
import {
  call,
  commands,
  events,
  inTauri,
  type Bootstrap,
  type BootstrapCache,
  type ProjectCounts,
  type ProjectFilter,
  type ProjectSort,
  type ProjectStatus,
  type ProjectSummary,
} from "~/ipc/client";
import { optimistic } from "~/lib/optimistic";
import { setProjectNav } from "./projectNav";
import { applyShortcuts } from "./shortcuts";

// ── Bootstrap ────────────────────────────────────────────────────────────────
const [bootstrap, setBootstrap] = createSignal<Bootstrap | null>(null);
export { bootstrap };

export async function loadBootstrap(): Promise<Bootstrap | null> {
  const [r, cached] = await Promise.all([call(commands.appBootstrap()), call(commands.appBootstrapCache())]);
  if (r.ok) {
    setBootstrap(r.data);
    applyShortcuts(r.data.shortcuts ?? {});
    // `--screen` deep links show real (seeded) state: the previous run's cache
    // would paint stale cards and counts over it.
    if (!r.data.frozen_now && cached.ok) applyBootstrapCache(cached.data);
  }
  return r.ok ? r.data : null;
}

/** Read profile, settings, components and the GitHub account again (the boot copy goes stale). */
export async function refreshBootstrap(): Promise<Bootstrap | null> {
  const r = await call(commands.appBootstrap());
  if (r.ok && r.data) setBootstrap(r.data);
  return bootstrap();
}

/**
 * Paint real content before the live commands answer: the previous run's project
 * cards and the last project's sidebar counts, collections and outline.
 */
export function applyBootstrapCache(cache: BootstrapCache | null | undefined) {
  if (!cache) return;
  if (cache.home) {
    setProjects("list", reconcile(cache.home.projects, { key: "id" }));
    setProjects({ counts: cache.home.counts, loaded: true, error: null });
    last = { filter: "all", sort: "recent" };
  }
  const nav = cache.nav;
  if (!nav || bootstrap()?.recent_project?.id !== nav.project_id) return;
  setProjectNav("counts", (c) => ({ ...c, library: nav.counts.library, reading: nav.counts.reading }));
  setProjectNav(
    "collections",
    nav.collections.map((c) => ({
      id: c.id,
      label: c.name,
      count: c.count,
      color: c.queue ? null : (c.color ?? "var(--c-accent)"),
    })),
  );
  setProjectNav(
    "outline",
    nav.chapters.map((c) => ({ number: c.number, title: c.title, done: c.done, sections: c.sections })),
  );
  setProjectNav("partsBefore", nav.parts_before.map((p) => ({ key: p.key, title: p.title })));
  setProjectNav("partsAfter", nav.parts_after.map((p) => ({ key: p.key, title: p.title })));
}

/** "Now" for relative dates: frozen in `--screen` mode so screenshots are reproducible. */
export function now(): Date {
  const frozen = bootstrap()?.frozen_now;
  return frozen ? new Date(frozen) : new Date();
}

/** Test/dev hook. */
export function setBootstrapForTests(b: Bootstrap | null) {
  setBootstrap(b);
}

// ── Projects ─────────────────────────────────────────────────────────────────
export type ProjectsState = {
  /** All non-archived + archived projects as returned for `filter`/`sort`. */
  list: ProjectSummary[];
  counts: ProjectCounts | null;
  filter: ProjectFilter;
  sort: ProjectSort;
  loaded: boolean;
  error: string | null;
};

const [projects, setProjects] = createStore<ProjectsState>({
  list: [],
  counts: null,
  filter: "all",
  sort: "recent",
  loaded: false,
  error: null,
});
export { projects };

let inflight: Promise<void> | null = null;
let last: { filter: ProjectFilter; sort: ProjectSort } | null = null;
const fetchedFor = (q: { filter: ProjectFilter; sort: ProjectSort }) => last?.filter === q.filter && last?.sort === q.sort;

/**
 * Fetch `projects_list` for the current filter/sort (coalesces concurrent calls).
 * If the query changed while a fetch was in flight, its stale result is dropped
 * and the current query is fetched right after.
 */
export function refetchProjects(): Promise<void> {
  if (inflight) {
    const q = { filter: projects.filter, sort: projects.sort };
    return inflight.then(() => (projects.filter === q.filter && projects.sort === q.sort && fetchedFor(q) ? undefined : refetchProjects()));
  }
  inflight = (async () => {
    const q = { filter: projects.filter, sort: projects.sort };
    const r = await call(commands.projectsList(q.filter, q.sort));
    if (projects.filter !== q.filter || projects.sort !== q.sort) return; // superseded
    last = q;
    if (r.ok) {
      setProjects("list", reconcile(r.data.projects, { key: "id" }));
      setProjects({ counts: r.data.counts, loaded: true, error: null });
    } else {
      setProjects({ loaded: true, error: r.error.message });
    }
  })().finally(() => (inflight = null));
  return inflight;
}

export function setProjectsQuery(q: { filter?: ProjectFilter; sort?: ProjectSort }) {
  setProjects(q);
  void refetchProjects();
}

/**
 * Summaries of projects opened outside the current home filter (palette, deep
 * links). The sidebar/switcher must still know their title.
 */
const [knownProjects, setKnownProjects] = createSignal<Record<string, ProjectSummary>>({});
export function rememberProject(p: ProjectSummary) {
  setKnownProjects((k) => ({ ...k, [p.id]: p }));
}
export function projectById(id: string): ProjectSummary | undefined {
  return projects.list.find((p) => p.id === id) ?? knownProjects()[id];
}
/** Fallback lookup when a route points at a project not in the current list. */
export async function ensureProjectSummary(id: string): Promise<ProjectSummary | undefined> {
  const known = projectById(id);
  if (known) return known;
  for (const filter of ["all", "archive"] as const) {
    const r = await call(commands.projectsList(filter, "recent"));
    if (r.ok) for (const p of r.data.projects) rememberProject(p);
    const found = projectById(id);
    if (found) return found;
  }
  return undefined;
}

/** Example optimistic mutation: change a project's status. */
export function setProjectStatus(id: string, status: ProjectStatus, onError?: (message: string) => void) {
  return optimistic(
    () => {
      const initialStatus = untrack(() => projectById(id)?.status);
      setProjects("list", (p) => p.id === id, "status", status);
      return () => initialStatus && setProjects("list", (p) => p.id === id, "status", initialStatus);
    },
    () => call(commands.projectsSetStatus(id, status)),
    (e) => onError?.(e.message),
  );
}

/** Test/dev hook. */
export function setProjectsForTests(list: ProjectSummary[], counts: ProjectCounts | null) {
  setProjects({ list, counts, loaded: true });
}

let listening = false;
/** Subscribe to Rust events that invalidate store data. Idempotent. */
export function listenStoreEvents() {
  if (listening || !inTauri) return;
  listening = true;
  // A Tauri event callback is an event handler (untracked by design), not a component scope.
  // eslint-disable-next-line solid/reactivity
  void events.projectsChanged.listen(() => void refetchProjects());
}

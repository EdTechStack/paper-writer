import { createMemo, createSignal, For, Show } from "solid-js";
import { Kbd } from "~/components";
import { t } from "~/i18n";
import { settings as settingsSlot, type SlotContentProps } from "~/shell/slots";
import { Check, Doc, DocumentSettings, GridMenu, Plus } from "~/design/icons";
import type { ProjectSummary } from "~/ipc/client";
import { SHORTCUTS } from "~/shell/shortcuts";
import { router } from "~/shell/router";
import { now, projectById, projects } from "~/shell/stores";
import { openProject, openProjectSetup } from "./actions";
import { switcherMeta, switcherTitle } from "./format";
import { openNewProject } from "./newProjectRequest";
import s from "./ProjectSwitcher.module.css";

/** Rows shown without a filter: the current project + the most recent others (Paper 00E). */
export const SWITCHER_ROWS = 4;

export type SwitcherRow =
  | { id: string; kind: "project"; project: ProjectSummary; current: boolean }
  | { id: "project-settings" | "all-projects" | "new-project"; kind: "action" };

/** Pure row model (unit-tested): current first, then by recency; typing filters all projects. */
export function switcherRows(list: readonly ProjectSummary[], currentId: string | null, query: string, at: Date): SwitcherRow[] {
  const q = query.trim().toLowerCase();
  const live = list.filter((p) => !p.archived && p.status !== "archived");
  const recency = (p: ProjectSummary) => Date.parse(p.last_opened ?? p.last_edited ?? "") || 0;
  const sorted = [...live].sort((a, b) => {
    if (a.id === currentId) return -1;
    if (b.id === currentId) return 1;
    return recency(b) - recency(a);
  });
  const matches = q
    ? sorted.filter((p) => `${p.title} ${p.short_title ?? ""} ${switcherMeta(p, at)}`.toLowerCase().includes(q))
    : sorted.slice(0, SWITCHER_ROWS);
  const rows: SwitcherRow[] = matches.map((p) => ({ id: p.id, kind: "project", project: p, current: p.id === currentId }));
  if (currentId) rows.push({ id: "project-settings", kind: "action" });
  rows.push({ id: "all-projects", kind: "action" }, { id: "new-project", kind: "action" });
  return rows;
}

/** 00E project switcher content (inside the shell's glass menu popover). */
export function ProjectSwitcher(props: SlotContentProps<undefined>) {
  const currentId = () => {
    const r = router.current();
    return r.kind === "project" || r.kind === "reader" ? r.projectId : null;
  };
  const [query, setQuery] = createSignal("");
  const rows = createMemo(() => switcherRows(projects.list, currentId(), query(), now()));
  // No row is highlighted until the pointer or the arrow keys pick one (Paper 00E);
  // while filtering, the first match is active so ↩ opens it.
  const [active, setActive] = createSignal<string | null>(null);
  const activeId = () => {
    const a = active();
    if (a && rows().some((r) => r.id === a)) return a;
    return query() ? (rows()[0]?.id ?? null) : null;
  };
  const currentIndex = () => rows().findIndex((r) => r.kind === "project" && r.current);
  const projectRows = () => rows().filter((r): r is Extract<SwitcherRow, { kind: "project" }> => r.kind === "project");

  const choose = (id: string) => {
    props.close();
    if (id === "project-settings") {
      const pid = currentId();
      const p = pid ? projectById(pid) : undefined;
      if (p?.read_only) void openProjectSetup(p.id, p.path);
      else if (pid) settingsSlot.open("project");
    } else if (id === "all-projects") router.navigate({ kind: "home", filter: "all" });
    else if (id === "new-project") openNewProject();
    else {
      const row = projectRows().find((r) => r.id === id);
      if (row && !row.current) openProject(row.project);
    }
  };

  const step = (d: number) => {
    const list = rows();
    let i = list.findIndex((r) => r.id === activeId());
    // First arrow press starts from the current project (↓ → the next one).
    if (i < 0) i = currentIndex() >= 0 ? currentIndex() : d > 0 ? -1 : 0;
    setActive(list[(i + d + list.length) % list.length]!.id);
  };

  const onKeyDown = (e: KeyboardEvent) => {
    if (e.key === "ArrowDown") step(1);
    else if (e.key === "ArrowUp") step(-1);
    else if (e.key === "Home") setActive(rows()[0]?.id ?? null);
    else if (e.key === "End") setActive(rows().at(-1)?.id ?? null);
    else if (e.key === "Enter") {
      const id = activeId();
      if (id) choose(id);
    } else if (e.key === "Escape" && query()) {
      e.stopPropagation();
      setQuery("");
      setActive(null);
    } else if (e.key === "Backspace") {
      setQuery((q) => q.slice(0, -1));
      setActive(null);
    } else if (e.key.length === 1 && !e.metaKey && !e.ctrlKey && !e.altKey) {
      setQuery((q) => q + e.key);
      setActive(null);
    } else return;
    e.preventDefault();
  };

  const rowId = (id: string) => `switcher-${id}`;

  return (
    <div
      class={s.menu}
      role="menu"
      aria-label={t("shell.switcher.label")}
      tabIndex={0}
      data-autofocus
      aria-activedescendant={activeId() ? rowId(activeId()!) : undefined}
      onKeyDown={onKeyDown}
      onPointerLeave={() => setActive(null)}
    >
      <div class={s.eyebrow}>
        <Show when={query()} fallback="Switch project">
          <span class={s.query} aria-live="polite">
            {query()}
          </span>
        </Show>
      </div>
      <For each={projectRows()}>
        {(r) => (
          <div
            id={rowId(r.id)}
            role="menuitemradio"
            aria-checked={r.current}
            class={s.row}
            classList={{ [s.active!]: activeId() === r.id, [s.current!]: r.current }}
            onPointerMove={() => setActive(r.id)}
            onClick={() => choose(r.id)}
          >
            <span class={s.icon}>
              <Doc color={r.current ? "var(--c-text-2)" : "var(--c-text-3)"} />
            </span>
            <span class={s.text}>
              <span class={s.title}>{switcherTitle(r.project, r.current)}</span>
              <span class={s.meta}>{switcherMeta(r.project, now(), r.current)}</span>
            </span>
            <span class={s.check}>
              <Show when={r.current}>
                <Check size={14} color="var(--c-text)" />
              </Show>
            </span>
          </div>
        )}
      </For>
      <Show when={query() && projectRows().length === 0}>
        <div class={s.empty}>{t("shell.switcher.empty", { query: query() })}</div>
      </Show>
      <div class={s.footer}>
        <div class={s.separator} role="separator" />
        <Show when={currentId()}>
          <div
            id={rowId("project-settings")}
            role="menuitem"
            class={s.action}
            classList={{ [s.active!]: activeId() === "project-settings" }}
            onPointerMove={() => setActive("project-settings")}
            onClick={() => choose("project-settings")}
          >
            <span class={s.icon}>
              <DocumentSettings color="var(--c-text-3)" />
            </span>
            <span class={s.actionLabel}>{t("menu.project.settings")}</span>
          </div>
        </Show>
        <div
          id={rowId("all-projects")}
          role="menuitem"
          class={s.action}
          classList={{ [s.active!]: activeId() === "all-projects" }}
          onPointerMove={() => setActive("all-projects")}
          onClick={() => choose("all-projects")}
        >
          <span class={s.icon}>
            <GridMenu color="var(--c-text-3)" />
          </span>
          <span class={s.actionLabel}>{t("shell.switcher.allProjects")}</span>
          <Show when={SHORTCUTS["go.all-projects"]}>{(keys) => <Kbd keys={keys()} />}</Show>
        </div>
        <div
          id={rowId("new-project")}
          role="menuitem"
          class={`${s.action} ${s.accent}`}
          classList={{ [s.active!]: activeId() === "new-project" }}
          onPointerMove={() => setActive("new-project")}
          onClick={() => choose("new-project")}
        >
          <span class={s.icon}>
            <Plus size={16} color="var(--c-accent)" />
          </span>
          <span class={s.actionLabel}>{t("shell.switcher.newProject")}</span>
          <Show when={SHORTCUTS["project.new"]}>{(keys) => <Kbd keys={keys()} />}</Show>
        </div>
      </div>
    </div>
  );
}

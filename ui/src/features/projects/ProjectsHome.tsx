import { createEffect, createMemo, createSignal, For, on, onCleanup, onMount, Show, type JSX } from "solid-js";
import { Button, EmptyState, Eyebrow, FilterSortButton, MenuPopover, Pill, type MenuEntry } from "~/components";
import type { Rect } from "~/components/lib/position";
import { Plus, CheckSmall, Create, createIcon } from "~/design/icons";
import { animate, fadeTo, flip, markZoomSource, move, reducedMotion, setInstant, spring } from "~/design/motion";
import { t } from "~/i18n";
import type { ProjectFilter, ProjectSort, ProjectSummary } from "~/ipc/client";
import { ENGINE_LABEL, KIND_LABEL, projectsSubtitle } from "~/lib/format";
import type { Route } from "~/shell/router";
import { useScreenReady } from "~/shell/screens";
import { bootstrap, now, projects, refetchProjects, setProjectsQuery } from "~/shell/stores";
import { useToolbar } from "~/shell/toolbarStore";
import { ComingLater } from "~/shell/Window";
import { SHORTCUTS } from "~/shell/shortcuts";
import {
  hiddenProjects,
  importProjectFolder,
  locateProject,
  openProject,
  openProjectSettings,
  removeProject,
  revealProject,
  setArchived,
  toggleSubmitted,
} from "./actions";
import { cardMeta, chapterBars, dueStat, heroProject } from "./format";
import { openNewProject } from "./newProjectRequest";
import { ProjectThumb } from "./ProjectThumb";
import { openOpenFromGithub } from "~/features/sync/openFromGithubRequest";
import { openOverleafSheet } from "~/features/adopt/request";
import s from "./ProjectsHome.module.css";

const newProjectLabel = () => {
  const key = SHORTCUTS["project.new"];
  const text = t("shell.projects.new");
  return key ? `${text} ${key}` : text;
};

/** "+" on the dashed New Project tile (14, Paper 00B). */
const PlusTile = createIcon("plus-tile", 14, 14, (sw) => <path d="M7 2v10M2 7h10" stroke-width={sw(1.6)} stroke-linecap="round" />);

const PROJECT_FILTERS: readonly ProjectFilter[] = ["all", "theses", "papers-reports", "archive"];

const FILTER_TITLE: Record<ProjectFilter, string> = {
  all: t("shell.projects.filter.all"),
  theses: t("shell.projects.filter.theses"),
  "papers-reports": t("shell.projects.filter.papersReports"),
  archive: t("shell.projects.filter.archive"),
};

export const SORT_OPTIONS = [
  { value: "recent", label: t("shell.projects.sort.recent") },
  { value: "due-date", label: t("shell.projects.sort.due") },
  { value: "alphabetical", label: t("shell.projects.sort.az") },
] as const satisfies readonly { value: ProjectSort; label: string }[];

/** Cards shown before "Show all N" (the 4th grid slot is the New Project tile). */
export const COLLAPSED_CARDS = 3;

/** B7: card grid intro plays once per session, never on Back. */
let homeIntroPlayed = false;

export function isProjectFilter(f: string): f is ProjectFilter {
  return (PROJECT_FILTERS as readonly string[]).includes(f);
}

/** 00B home view (registered for the `home` route). */
export function ProjectsHome(props: { route: Route }) {
  const filter = () => (props.route.kind === "home" ? props.route.filter : "all");
  return (
    <Show when={isProjectFilter(filter())} fallback={<ComingLater route={props.route} />}>
      <ProjectsBrowser filter={filter() as ProjectFilter} />
    </Show>
  );
}

function ProjectsBrowser(props: { filter: ProjectFilter }) {
  let gridEl: HTMLDivElement | undefined;
  const withGridMotion = (mutate: () => void | Promise<void>) => {
    if (!gridEl) {
      void mutate();
      return;
    }
    void flip(gridEl, mutate, { ghost: true });
  };
  const changeSort = (sort: ProjectSort) =>
    withGridMotion(async () => {
      setProjectsQuery({ sort });
      await refetchProjects();
    });
  // The sidebar filter drives `projects_list` (Issue 1 §7.2).
  createEffect(() => {
    if (projects.filter !== props.filter || !projects.loaded) {
      if (!projects.loaded) setProjectsQuery({ filter: props.filter });
      else
        withGridMotion(async () => {
          setProjectsQuery({ filter: props.filter });
          await refetchProjects();
        });
    }
  });
  const synced = () => projects.loaded && projects.filter === props.filter;
  useScreenReady(synced);

  // B7: first appearance per session, 24 ms stagger (max 6 steps), never on Back.
  createEffect(
    on(synced, (ready) => {
      if (!ready || homeIntroPlayed || !gridEl) return;
      homeIntroPlayed = true;
      queueMicrotask(() => {
        if (!gridEl) return;
        const cards = Array.from(gridEl.querySelectorAll<HTMLElement>("[data-project-card], [data-new-project-tile]"));
        cards.forEach((el, i) => {
          if (reducedMotion()) {
            fadeTo(el, { opacity: [0, 1] }, "base");
            return;
          }
          setInstant(el, { opacity: 0, y: 6 });
          animate(el, { opacity: 1, y: 0 }, { ...spring.default, delay: Math.min(i, 5) * 0.024 });
        });
      });
    }),
  );

  const visible = createMemo(() => projects.list.filter((p) => !hiddenProjects().has(p.id)));
  const hero = createMemo(() => (props.filter === "all" ? heroProject(visible()) : undefined));
  const rest = createMemo(() => visible().filter((p) => p.id !== hero()?.id));
  const [expanded, setExpanded] = createSignal(false);
  const cards = () => (expanded() ? rest() : rest().slice(0, COLLAPSED_CARDS));
  const total = () => (props.filter === "all" ? (projects.counts?.all ?? visible().length) : visible().length);
  const [newMenu, setNewMenu] = createSignal(false);
  let newButton: HTMLButtonElement | undefined;

  useToolbar(() => ({
    title: FILTER_TITLE[props.filter],
    subtitle: !projects.loaded
      ? undefined
      : props.filter === "all"
        ? projectsSubtitle(projects.counts)
        : `${visible().length} ${visible().length === 1 ? "project" : "projects"}`,
    gap: 8,
    trailing: (
      <>
        <FilterSortButton
          label={t("shell.projects.sort")}
          active={false}
          sections={[
            {
              id: "sort",
              label: "Sort by",
              value: projects.sort,
              options: SORT_OPTIONS,
              onChange: (sort) => changeSort(sort as ProjectSort),
            },
          ]}
        />
        <Button
          ref={(el) => (newButton = el)}
          variant="create"
          label={newProjectLabel()}
          icon={<Create />}
          onClick={() => setNewMenu((v) => !v)}
        />
      </>
    ),
  }));

  return (
    <div class={s.scroll}>
      <Show
        when={!synced() || visible().length > 0 || props.filter !== "all"}
        fallback={
          <EmptyState
            size="hero"
            title={t("shell.projects.empty.title")}
            message={t("shell.projects.empty.message")}
            action={
              <Button size={30} icon={<Plus />} onClick={() => openNewProject()}>
                {t("shell.projects.new")}
              </Button>
            }
          />
        }
      >
        <div class={s.content}>
          <Show when={hero()}>
            {(p) => (
              <section class={s.section} aria-label={t("shell.projects.continue")}>
                <Eyebrow>{t("shell.projects.continue")}</Eyebrow>
                <HeroCard project={p()} />
              </section>
            )}
          </Show>
          <section class={s.section} aria-label={FILTER_TITLE[props.filter]}>
            <div class={s.sectionHead}>
              <Eyebrow>{props.filter === "all" ? "All projects" : FILTER_TITLE[props.filter]}</Eyebrow>
              <Show when={rest().length > COLLAPSED_CARDS}>
                <button type="button" class={s.showAll} onClick={() => setExpanded((e) => !e)}>
                  {expanded() ? "Show less" : `Show all ${total()}`}
                </button>
              </Show>
            </div>
            <div ref={(el) => (gridEl = el)} class={s.grid} data-project-grid>
              <For each={cards()}>{(p) => <ProjectCard project={p} />}</For>
              <Show when={props.filter !== "archive"}>
                <NewProjectTile />
              </Show>
            </div>
            <Show when={synced() && cards().length === 0 && props.filter === "archive"}>
              <EmptyState message="Archived projects show up here." />
            </Show>
          </section>
        </div>
      </Show>
      <MenuPopover
        open={newMenu()}
        onClose={() => setNewMenu(false)}
        anchor={newButton}
        placement="bottom-end"
        offset={4}
        width={230}
        label={t("shell.projects.newMenu")}
        items={[
          { id: "new", label: t("shell.action.newProject"), shortcut: SHORTCUTS["project.new"] },
          { id: "github", label: t("shell.projects.openFromGithub") },
        ]}
        onSelect={(id) => {
          setNewMenu(false);
          if (id === "github") openOpenFromGithub();
          else openNewProject();
        }}
      />
    </div>
  );
}

// ── Hero ────────────────────────────────────────────────────────────────────

function HeroCard(props: { project: ProjectSummary }) {
  const p = () => props.project;
  const progress = () => chapterBars(p());
  const due = () => dueStat(p().due, now());
  const author = () => bootstrap()?.profile.name ?? null;
  let cardEl!: HTMLElement;
  return (
    <article ref={cardEl} class={s.hero} onContextMenu={(e) => openContextMenu(e, p())}>
      <ProjectThumb variant="hero" src={p().thumbnail_url} title={p().title} kind={p().kind} author={author()} />
      <div class={s.heroBody}>
        <div class={s.pills}>
          <Pill shape="chip" tone="accent">
            {KIND_LABEL[p().kind]}
          </Pill>
          <Pill shape="chip" tone="neutral" mono>
            {ENGINE_LABEL[p().engine]}
          </Pill>
        </div>
        <h2 class={s.heroTitle}>{p().title}</h2>
        <div class={s.heroSpacer} />
        <div class={s.heroFooter}>
          <Show when={progress().label}>
            <div class={s.progress}>
              <div class={s.bars} role="img" aria-label={progress().label!}>
                <For each={progress().bars}>
                  {(v, i) => (
                    <span
                      class={s.bar}
                      classList={{
                        [s.barDone!]: v >= 1,
                        [s.barPartial!]: v < 1 && i() + 1 === (p().current_chapter ?? -1),
                      }}
                      style={{ "--p": `${Math.round(v * 100)}%` } as JSX.CSSProperties}
                    />
                  )}
                </For>
              </div>
              <div class={s.progressLabel}>{progress().label}</div>
            </div>
          </Show>
          <Show when={p().page_count != null}>
            <div class={s.stat}>
              <div class={s.statValue}>{p().page_count}</div>
              <div class={s.statCaption}>{p().page_count === 1 ? "page" : "pages"}</div>
            </div>
          </Show>
          <Show when={due()}>
            {(d) => (
              <div class={s.stat}>
                <div class={s.statValue}>{d().value}</div>
                <div class={s.statCaption}>{d().caption}</div>
              </div>
            )}
          </Show>
          <div class={s.flex} />
          <Button
            size={30}
            onClick={() => {
              markZoomSource(cardEl);
              openProject(p());
            }}
          >
            {t("shell.projects.continueWriting")}
          </Button>
        </div>
      </div>
    </article>
  );
}

// ── Grid ────────────────────────────────────────────────────────────────────

function ProjectCard(props: { project: ProjectSummary }) {
  const p = () => props.project;
  let tile!: HTMLDivElement;
  let cardEl!: HTMLElement;
  const lift = (on: boolean) => {
    if (p().missing) return;
    move(tile, { y: on ? -2 : 0 }, "snappy");
  };
  return (
    <article
      ref={cardEl}
      class={s.card}
      classList={{ [s.missing!]: p().missing }}
      data-flip-key={p().id}
      data-project-card
      onPointerEnter={() => lift(true)}
      onPointerLeave={() => lift(false)}
      onContextMenu={(e) => openContextMenu(e, p())}
    >
      <button
        type="button"
        class={s.cardButton}
        disabled={p().missing}
        onClick={() => {
          markZoomSource(cardEl);
          openProject(p());
        }}
        onFocus={() => lift(true)}
        onBlur={() => lift(false)}
      >
        <span class={s.srOnly}>{`Open ${p().title}`}</span>
        {/* Decorative: the name above is the button's accessible name. */}
        <div ref={tile} class={s.lift} aria-hidden="true">
          <ProjectThumb variant="card" src={p().thumbnail_url} title={p().title} kind={p().kind} byline={null}>
            <Show when={p().status === "submitted"}>
              {/* Decorative inside the button: the card meta already says "Submitted". */}
              <span class={s.status} aria-hidden="true">
                <Pill shape="status" tone="success" icon={<CheckSmall color="var(--c-success)" />}>
                  {t("shell.projects.submitted")}
                </Pill>
              </span>
            </Show>
          </ProjectThumb>
        </div>
      </button>
      <div class={s.cardText}>
        <div class={s.cardTitle}>{p().title}</div>
        <Show
          when={!p().missing}
          fallback={
            <div class={s.cardMeta}>
              <span class={s.missingText}>{t("shell.projects.folderMissing")}</span>
              <span>·</span>
              <button type="button" class={s.inlineLink} onClick={() => void locateProject(p())}>
                {t("shell.projects.locate")}
              </button>
            </div>
          }
        >
          <div class={s.cardMeta}>
            <span class={s.metaText}>{cardMeta(p(), now())}</span>
            <Pill shape="tag" tone="neutral">
              {ENGINE_LABEL[p().engine]}
            </Pill>
          </div>
        </Show>
      </div>
    </article>
  );
}

function NewProjectTile() {
  let tile!: HTMLButtonElement;
  return (
    <div class={s.card} data-new-project-tile>
      <button
        ref={tile}
        type="button"
        class={s.newTile}
        onPointerEnter={() => move(tile, { y: -2 }, "snappy")}
        onPointerLeave={() => move(tile, { y: 0 }, "snappy")}
        onClick={() => openNewProject()}
      >
        <span class={s.plusDisc}>
          <PlusTile />
        </span>
        <span class={s.newLabel}>{t("shell.projects.new")}</span>
      </button>
      <div class={s.cardText}>
        <div class={s.newTitle}>{t("shell.projects.newTile.title")}</div>
        <div class={s.newMeta}>
          {t("shell.projects.newTile.import")}{" "}
          <button type="button" class={s.inlineMuted} onClick={() => openOverleafSheet()}>
            {t("shell.projects.newTile.overleaf")}
          </button>{" "}
          /{" "}
          <button type="button" class={s.inlineMuted} onClick={() => void importProjectFolder()}>
            {t("shell.projects.newTile.folder")}
          </button>
        </div>
      </div>
    </div>
  );
}

// ── Context menu ────────────────────────────────────────────────────────────

const [menu, setMenu] = createSignal<{ project: ProjectSummary; at: Rect } | null>(null);

function openContextMenu(e: MouseEvent, p: ProjectSummary) {
  e.preventDefault();
  setMenu({ project: p, at: { x: e.clientX, y: e.clientY, width: 0, height: 0 } });
}

export function menuEntries(p: ProjectSummary): MenuEntry[] {
  const archived = p.archived || p.status === "archived";
  return [
    { id: "open", label: "Open", disabled: p.missing },
    { id: "project-settings", label: t("menu.project.settings"), disabled: p.missing },
    { id: "reveal", label: t("folder.reveal"), disabled: p.missing },
    { kind: "separator" },
    { id: "submitted", label: p.status === "submitted" ? "Mark as Writing" : "Mark as Submitted", disabled: archived },
    { id: "archive", label: archived ? "Restore from Archive" : "Archive" },
    { kind: "separator" },
    { id: "remove", label: "Remove from list", tone: "danger" },
  ];
}

function runMenu(id: string, p: ProjectSummary) {
  if (id === "open") openProject(p);
  else if (id === "project-settings") openProjectSettings(p);
  else if (id === "reveal") revealProject(p.id);
  else if (id === "submitted") void toggleSubmitted(p);
  else if (id === "archive") void setArchived(p, !(p.archived || p.status === "archived"));
  else if (id === "remove") void removeProject(p);
}

/** One context menu for all cards (mounted once by the home view). */
export function ProjectContextMenu() {
  onMount(() => {
    const close = () => setMenu(null);
    window.addEventListener("blur", close);
    onCleanup(() => window.removeEventListener("blur", close));
  });
  return (
    <Show when={menu()}>
      {(m) => (
        <MenuPopover
          open
          onClose={() => setMenu(null)}
          anchor={m().at}
          placement="bottom-start"
          offset={2}
          width={220}
          label={`Actions for ${m().project.title}`}
          items={menuEntries(m().project)}
          onSelect={(id) => runMenu(id, m().project)}
        />
      )}
    </Show>
  );
}

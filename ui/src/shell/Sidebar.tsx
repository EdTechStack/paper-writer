import { createEffect, For, on, onCleanup, onMount, Show } from "solid-js";
import { Avatar } from "~/components/Avatar";
import { IconButton } from "~/components/IconButton";
import { SearchField } from "~/components/SearchField";
import { CollectionRow, OutlinePartRow, OutlineRow, SectionAction, SidebarItem, SidebarSection } from "~/components/SidebarItem";
import {
  AllNotes,
  AllPapers,
  AllProjects,
  Archive,
  Books,
  BookOpen,
  Cap,
  ChevronUpDown,
  Clock,
  Doc,
  DocumentSettings,
  Export,
  Gear,
  Notes,
  Pencil,
  Plus,
  Quote,
  SidebarLeft,
  Template,
  type IconComponent,
} from "~/design/icons";
import { move, setInstant, bindPress } from "~/design/motion";
import { zoomed } from "~/design/zoom";
import { t } from "~/i18n";
import { formatCount, KIND_LABEL } from "~/lib/format";
import { BackupIndicator } from "~/features/sync/BackupIndicator";
import { updaterStatus, updateReady } from "~/features/updates/store";
import { dispatch, SHORTCUTS } from "./actions";
import { palette, setSwitcherAnchor, settings, switcher } from "./slots";
import { projectNav, projectNavHandlers, setProjectNav } from "./projectNav";
import { router, type HomeFilter, type ProjectView, type Route } from "./router";
import { useScreenReady } from "./screens";
import { bootstrap, ensureProjectSummary, projectById, projects } from "./stores";
import { toggleSidebar } from "./ui";
import { isMac } from "~/lib/platform";
import { TitlebarStart } from "./AppMenu";
import s from "./Sidebar.module.css";

type NavDef = { id: string; label: string; icon: IconComponent; count?: () => string | number | null | undefined };

/** Which nav id is selected for a route (drives the sliding pill). */
export function selectedNavId(route: Route): string | null {
  if (route.kind === "home") return `home:${route.filter}`;
  if (route.kind === "templates") return "home:templates";
  if (route.kind === "project") return `project:${route.view}`;
  return null;
}

/**
 * Contextual lower section: Outline on Write routes, Collections on every other
 * project route (including overlays, which keep the route underneath).
 */
export function contextualSection(route: Route): "collections" | "outline" | null {
  if (route.kind !== "project") return null;
  // 04A Document Settings keeps the outline (it previews the same document).
  if (route.view === "manuscript" || route.view === "frontmatter") return "outline";
  return "collections";
}

/**
 * Sidebar card (00B home mode, 01A project mode). One absolutely positioned
 * white pill slides between nav items with `spring.default`.
 */
export function Sidebar(props: { /** Over the reader, whose toolbar has the app menu already. */ overlay?: boolean }) {
  let nav!: HTMLElement;
  let pill!: HTMLDivElement;
  let header: HTMLButtonElement | undefined;
  // The gear dot must be settled before a snapshot (01A-update-dot).
  useScreenReady(() => updateReady() || updaterStatus() !== null);

  const route = () => router.current();
  const projectId = () => {
    const r = route();
    return r.kind === "project" || r.kind === "reader" ? r.projectId : null;
  };
  const project = () => (projectId() ? projectById(projectId()!) : undefined);
  createEffect(() => {
    const id = projectId();
    if (id && !projectById(id)) void ensureProjectSummary(id);
  });
  const counts = () => projects.counts;

  const homeNav: NavDef[] = [
    { id: "home:all", label: t("shell.nav.allProjects"), icon: AllProjects, count: () => counts()?.all },
    { id: "home:theses", label: t("shell.nav.theses"), icon: Cap, count: () => counts()?.theses },
    { id: "home:papers-reports", label: t("shell.nav.papersReports"), icon: Doc, count: () => counts()?.papers_reports },
    { id: "home:archive", label: t("shell.nav.archive"), icon: Archive, count: () => counts()?.archive },
  ];
  const acrossNav: NavDef[] = [
    { id: "home:all-papers", label: t("shell.nav.allPapers"), icon: AllPapers, count: () => counts()?.all_papers },
    { id: "home:all-notes", label: t("shell.nav.allNotes"), icon: AllNotes, count: () => counts()?.all_notes },
    { id: "home:templates", label: t("shell.nav.templates"), icon: Template, count: () => counts()?.templates },
  ];
  const pc = (v: ProjectView) => () => {
    const c = projectNav.counts[v];
    return typeof c === "number" ? formatCount(c) : c;
  };
  const research: NavDef[] = [
    { id: "project:library", label: t("shell.nav.library"), icon: Books, count: pc("library") },
    { id: "project:reading", label: t("shell.nav.reading"), icon: BookOpen, count: pc("reading") },
    { id: "project:notes", label: t("shell.nav.notes"), icon: Notes, count: pc("notes") },
  ];
  const writing: NavDef[] = [
    // Manuscript keeps files hidden: no ".typ" meta (C7).
    { id: "project:manuscript", label: t("shell.nav.manuscript"), icon: Pencil },
    { id: "project:frontmatter", label: t("shell.nav.frontmatter"), icon: DocumentSettings, count: pc("frontmatter") },
    { id: "project:citations", label: t("shell.nav.citations"), icon: Quote, count: pc("citations") },
  ];
  const projectSection: NavDef[] = [
    { id: "project:history", label: t("shell.nav.history"), icon: Clock, count: pc("history") },
    { id: "project:export", label: t("shell.nav.export"), icon: Export, count: pc("export") },
  ];

  const select = (id: string) => {
    const [mode, key] = id.split(":") as ["home" | "project", string];
    if (mode === "home") {
      if (key === "templates") router.navigate({ kind: "templates" });
      else router.navigate({ kind: "home", filter: key as HomeFilter });
    } else if (projectId()) {
      router.navigate({ kind: "project", projectId: projectId()!, view: key as ProjectView });
    }
  };

  const shortcutFor = (id: string) => {
    const [mode, key] = id.split(":");
    return mode === "project" ? SHORTCUTS[`go.${key as ProjectView}`] : undefined;
  };

  const item = (d: NavDef) => {
    const selected = () => selectedNavId(route()) === d.id;
    return (
      <SidebarItem
        id={d.id}
        icon={d.icon({ size: 17, filled: selected() })}
        label={d.label}
        count={d.count ? (d.count() ?? "") : undefined}
        selected={selected()}
        onSelect={() => select(d.id)}
        shortcut={shortcutFor(d.id)}
      />
    );
  };

  // ── Sliding selection pill ──────────────────────────────────────────────
  let lastMode: string | null = null;
  const placePill = (animate: boolean) => {
    const id = selectedNavId(route());
    const el = id ? nav.querySelector<HTMLElement>(`[data-nav-id="${id}"]`) : null;
    if (!el) {
      pill.style.opacity = "0";
      return;
    }
    // UI zoom 90–130 %: `zoomed` turns the offset into a CSS length. `top` instead of a transform: WebKit
    // scales transforms by the zoom factor and the pill would land on another row.
    const to = { top: `${zoomed(el.offsetTop)}px`, height: `${el.offsetHeight}px` };
    // Same target as the slide already running (or at rest): leave it alone.
    // Manuscript / Document Settings swap Collections for the Outline below,
    // which resizes the nav and used to snap the pill mid-slide.
    if (target && target.top === to.top && target.height === to.height && pill.style.opacity === "1") return;
    target = to;
    if (animate && pill.style.opacity === "1") move(pill, to, "default");
    else setInstant(pill, to);
    pill.style.opacity = "1";
  };
  let target: { top: string; height: string } | null = null;
  onMount(() => {
    placePill(false);
    if (typeof ResizeObserver !== "undefined") {
      const ro = new ResizeObserver(() => placePill(false));
      ro.observe(nav);
      onCleanup(() => ro.disconnect());
    }
  });
  createEffect(
    on(
      () => [selectedNavId(route()), projectId() ? "project" : "home", projectNav.outline.length, projectNav.collections.length],
      ([, mode]) => {
        // Measure after the DOM for the new route has rendered; never slide across modes.
        const sameMode = lastMode === mode;
        lastMode = mode as string;
        queueMicrotask(() => placePill(sameMode));
      },
      { defer: true },
    ),
  );

  const name = () => bootstrap()?.profile.name ?? bootstrap()?.github?.name ?? "";
  const projectHeadTitle = () => {
    const p = project();
    if (!p) return t("shell.sidebar.projectFallback");
    return KIND_LABEL[p.kind];
  };
  const projectHeadSubtitle = () => {
    const p = project();
    if (!p) return "";
    return p.short_title ?? p.title;
  };

  return (
    <aside class={s.sidebar} aria-label={t("shell.sidebar.label")}>
      <div class={s.titlebar} data-tauri-drag-region>
        <Show when={isMac || !props.overlay} fallback={<span />}>
          <TitlebarStart lights={s.lights!} />
        </Show>
        <button
          ref={(el) => onCleanup(bindPress(el))}
          type="button"
          class={s.toggle}
          aria-label={SHORTCUTS["view.toggle-sidebar"] ? t("shell.sidebar.hide", { sidebar: SHORTCUTS["view.toggle-sidebar"] ?? "" }) : t("shell.sidebar.hideTitle")}
          title={t("shell.sidebar.hideTitle")}
          onClick={toggleSidebar}
        >
          <SidebarLeft size={18} filled />
        </button>
      </div>

      <Show when={projectId()}>
        <button
          ref={(el) => {
            header = el;
            setSwitcherAnchor(el);
          }}
          type="button"
          class={s.projectHeader}
          classList={{ [s.open!]: switcher.isOpen() }}
          aria-haspopup="menu"
          aria-expanded={switcher.isOpen()}
          onClick={() => {
            if (header) setSwitcherAnchor(header);
            switcher.toggle();
          }}
        >
          <span class={s.docTile}>
            <Cap size={16} color="var(--c-text-2)" />
          </span>
          <span class={s.projectText}>
            <span class={s.projectTitle}>{projectHeadTitle()}</span>
            <span class={s.projectSubtitle}>{projectHeadSubtitle()}</span>
          </span>
          <ChevronUpDown class={s.updown} />
        </button>
      </Show>

      <SearchField
        variant="sidebar"
        placeholder={projectId() ? t("shell.sidebar.search") : t("shell.sidebar.searchAll")}
        shortcut={SHORTCUTS["search.palette"]}
        onActivate={() => palette.open()}
      />

      <nav ref={nav} class={s.nav} aria-label={projectId() ? t("shell.sidebar.navProject") : t("shell.sidebar.navProjects")}>
        <div ref={pill} class={s.pill} aria-hidden="true" />
        <Show
          when={projectId()}
          fallback={
            <>
              <SidebarSection title={t("shell.section.projects")}>
                <For each={homeNav}>{item}</For>
              </SidebarSection>
              <SidebarSection title={t("shell.section.acrossProjects")}>
                <For each={acrossNav}>{item}</For>
              </SidebarSection>
            </>
          }
        >
          <SidebarSection title={t("shell.section.research")}>
            <For each={research}>{item}</For>
          </SidebarSection>
          <SidebarSection title={t("shell.section.writing")}>
            <For each={writing}>{item}</For>
          </SidebarSection>
          <SidebarSection title={t("shell.section.project")}>
            <For each={projectSection}>{item}</For>
          </SidebarSection>
          <Show when={contextualSection(route()) === "collections" && projectNav.collections.length > 0}>
            <SidebarSection
              title={t("shell.section.collections")}
              action={
                <Show when={projectNavHandlers.onNewCollection}>
                  <SectionAction
                    label={t("shell.sidebar.newCollection")}
                    icon={<Plus size={10} />}
                    onClick={(el) => projectNavHandlers.onNewCollection?.(el)}
                  />
                </Show>
              }
            >
              <For each={projectNav.collections}>
                {(c) => (
                  <CollectionRow
                    id={c.id}
                    dropTarget={projectNav.dropTarget === c.id}
                    onContextMenu={(e) => projectNavHandlers.onCollectionMenu?.(c.id, e)}
                    label={c.label}
                    count={c.count}
                    color={c.color}
                    selected={projectNav.collection === c.id}
                    onSelect={() => {
                      setProjectNav("collection", (cur) => (cur === c.id ? null : c.id));
                      projectNavHandlers.onCollection?.(c.id);
                    }}
                  />
                )}
              </For>
            </SidebarSection>
          </Show>
          <Show when={contextualSection(route()) === "outline" && projectNav.outline.length + projectNav.partsBefore.length > 0}>
            <SidebarSection title={t("shell.section.outline")}>
              <For each={projectNav.partsBefore}>
                {(p) => (
                  <OutlinePartRow
                    part={p}
                    onSelect={() => projectNavHandlers.onPart?.(p)}
                    onSelectSection={(i) => projectNavHandlers.onPart?.(p, i)}
                  />
                )}
              </For>
              <For each={projectNav.outline}>
                {(ch) => (
                  <OutlineRow
                    chapter={ch}
                    onSelect={() => projectNavHandlers.onChapter?.(ch)}
                    onSelectSection={(i) => projectNavHandlers.onSection?.(ch, i)}
                    onContextMenu={(e) => projectNavHandlers.onChapterMenu?.(ch, e)}
                    onPointerDown={(e, row) => projectNavHandlers.onChapterPointerDown?.(ch, e, row)}
                  />
                )}
              </For>
              <For each={projectNav.partsAfter}>
                {(p) => (
                  <OutlinePartRow
                    part={p}
                    onSelect={() => projectNavHandlers.onPart?.(p)}
                    onSelectSection={(i) => projectNavHandlers.onPart?.(p, i)}
                  />
                )}
              </For>
            </SidebarSection>
          </Show>
        </Show>
      </nav>

      <div class={s.spacer} />

      <footer class={s.footer}>
        <Avatar name={name() || "?"} src={bootstrap()?.github?.avatar_url} />
        <span class={s.name}>{name()}</span>
        <BackupIndicator />
        <span class={s.gearWrap} title={updateReady() ? "Settings · Update ready" : undefined}>
          <IconButton
            variant="plain"
            class={s.gear}
            label={SHORTCUTS["settings.open"] ? t("shell.sidebar.settings", { settings: SHORTCUTS["settings.open"] ?? "" }) : t("shell.sidebar.settingsPlain")}
            icon={<Gear size={17} />}
            onClick={() => (settings.isOpen() ? settings.close() : dispatch("settings.open"))}
          />
          <Show when={updateReady()}>
            <span class={s.updateDot} style={{ background: "var(--c-accent)" }} aria-hidden="true" />
          </Show>
        </span>
      </footer>
    </aside>
  );
}

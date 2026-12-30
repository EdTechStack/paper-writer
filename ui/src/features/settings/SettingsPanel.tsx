/**
 * Settings panel (Issue 13 §4, boards 20H–20M). Left: search + two groups,
 * "All projects" and "This project" (blue, under a hairline). Right: the
 * selected pane, or — while searching — the hits of both groups, all projects
 * first. Each page says in its header whether it changes all projects or only
 * the open one. The "Keyboard shortcuts" page asks the shell's settings window
 * for the large size (1300×882, or 1060×680 with an icon-only sidebar under
 * ~1240 px), animated through `~/design/motion`.
 */
import { createEffect, createMemo, createSignal, For, on, onCleanup, onMount, Show, untrack, type JSX } from "solid-js";
import { Dynamic } from "solid-js/web";
import { updateReady } from "~/features/updates/store";
import { SearchField } from "~/components";
import { cx } from "~/components/lib/overlay";
import { animate, reducedMotion, spring } from "~/design/motion";
import { Search } from "~/design/icons";
import type { SlotContentProps } from "~/shell/slots";
import { useScreenReady } from "~/shell/screens";
import { ensureProjectSummary } from "~/shell/stores";
import { t } from "~/i18n";
import { createSettingsSearch, SPane } from "./SettingsSearch";
import {
  ALL_PANES,
  isProjectPane,
  PANE_KEYWORDS,
  paneAvailable,
  paneSpec,
  PROJECT_PANES,
  resolvePaneId,
  SCOPE_COMPUTER,
  type PaneId,
} from "./panes";
import { settingsPanelSize, type PanelSize } from "./panelSize";
import { openProjectId, projectShortName, projectSummaryFor } from "./projectSettings";
import {
  consumeSettingsScrollEnd,
  consumeSettingsSearch,
  lastSettingsPage,
  loadSettings,
  noteSettingsPage,
  settingsLoaded,
} from "./store";
import { CapIcon, MonitorIcon } from "./navIcons";
import s from "./SettingsPanel.module.css";

const sizeKey = (z: PanelSize) => `${z.width}x${z.height}`;

export function SettingsPanel(props: SlotContentProps<string>) {
  const hasProject = () => !!openProjectId();
  const shortcutsRegistered = () => paneAvailable("shortcuts");
  const initial = untrack(() => {
    const pane = resolvePaneId(props.arg, {
      hasProject: hasProject(),
      shortcutsRegistered: shortcutsRegistered(),
      last: lastSettingsPage(hasProject()),
    });
    noteSettingsPage(pane);
    return pane;
  });
  const [pane, setPane] = createSignal<PaneId>(initial);
  const [query, setQuery] = createSignal(untrack(() => consumeSettingsSearch() ?? ""));
  const [narrow, setNarrow] = createSignal(false);
  const [narrowSearch, setNarrowSearch] = createSignal(false);
  const searching = () => query().trim().length > 0;
  const search = createSettingsSearch(query);
  const project = createMemo(() => projectSummaryFor(openProjectId()));
  const projectName = () => projectShortName(project()) || t("shell.settings.scope.thisProject");
  let content!: HTMLDivElement;
  let body!: HTMLDivElement;
  let nav!: HTMLElement;
  let root!: HTMLDivElement;
  let host: HTMLElement | null = null;
  let shownSize: PanelSize | null = null;
  let searchInput: HTMLInputElement | undefined;

  // Narrow window (20G): the shortcuts page switches to the icon-only sidebar.
  onMount(() => {
    const mq = typeof window !== "undefined" && window.matchMedia ? window.matchMedia("(max-width: 1239px)") : null;
    if (!mq) return;
    setNarrow(mq.matches);
    const onChange = (e: MediaQueryListEvent) => setNarrow(e.matches);
    mq.addEventListener?.("change", onChange);
    onCleanup(() => mq.removeEventListener?.("change", onChange));
  });

  // The shell owns the window chrome; the page asks it for its size (brief:
  // own lines in SettingsPanel, never the host). The close button lives in the
  // top-right corner of the panel, so it stays inside while the panel grows.
  // The window can be smaller than the page's size (CSS max-width/-height). The
  // animation runs between the sizes really shown: with the wanted ones the height
  // met its limit early and the width kept growing alone.
  const shown = (el: HTMLElement) => {
    const c = getComputedStyle(el);
    return { width: Number.parseFloat(c.width), height: Number.parseFloat(c.height) };
  };
  const applySize = (size: PanelSize, animateChange: boolean) => {
    const el = host;
    if (!el) return;
    const changed = !!shownSize && sizeKey(shownSize) !== sizeKey(size);
    shownSize = size;
    const settle = () => {
      el.style.width = `${size.width}px`;
      el.style.height = `${size.height}px`;
    };
    if (!animateChange || !changed || reducedMotion()) return settle();
    const from = shown(el);
    settle();
    const to = shown(el);
    el.style.width = `${from.width}px`;
    el.style.height = `${from.height}px`;
    // Back to the wanted size at the end, so a window made larger later gives the page its room.
    void animate(el, { width: [from.width, to.width], height: [from.height, to.height] }, spring.sheet).finished.then(
      () => shownSize === size && settle(),
    );
  };

  onMount(() => {
    host = (root.closest('[role="dialog"]') as HTMLElement | null) ?? null;
    shownSize = settingsPanelSize(pane(), narrow());
    applySize(shownSize, false);
  });

  createEffect(
    on(
      [pane, narrow],
      ([p, n]) => applySize(settingsPanelSize(p, n), true),
      { defer: true },
    ),
  );

  // Keep the short name for "This project" even when the summary came from a
  // deep link outside the current home filter.
  createEffect(() => {
    const id = openProjectId();
    if (id && !projectSummaryFor(id)) void ensureProjectSummary(id);
  });

  // `settings.open("library")` / `settings.open("account")` while already open
  // switches panes, also when the same page is asked for again after the user
  // moved away (openSeq changes). `settings.open()` has no page and keeps the
  // current/last page. Old and unknown ids always land on a real page.
  createEffect(
    on(
      [() => props.arg, () => props.openSeq],
      ([a]) => {
        const next = resolvePaneId(a, {
          hasProject: hasProject(),
          shortcutsRegistered: shortcutsRegistered(),
          last: lastSettingsPage(hasProject()),
        });
        select(next);
      },
      { defer: true },
    ),
  );

  // A project page cannot stay open when the project closes.
  createEffect(
    on(
      () => openProjectId(),
      (id) => {
        if (!id && isProjectPane(pane())) select("general");
      },
      { defer: true },
    ),
  );

  onMount(() => {
    void loadSettings();
    // Deep links with a query (20M) show the search field focused, with its ring and clear button.
    if (query()) queueMicrotask(() => searchInput?.focus());
  });
  useScreenReady(settingsLoaded);

  // 17C deep links open General scrolled to its end (Graphics row in view).
  createEffect(
    on([pane, settingsLoaded], () => {
      if (pane() !== "general" || !consumeSettingsScrollEnd()) return;
      const toEnd = () => {
        if (body) body.scrollTop = body.scrollHeight;
      };
      queueMicrotask(toEnd);
      requestAnimationFrame(toEnd);
    }),
  );

  function select(id: PaneId) {
    setQuery("");
    setNarrowSearch(false);
    setPane(id);
    noteSettingsPage(id);
    if (body) body.scrollTop = 0;
  }

  const paneList = (ids: readonly PaneId[]) => ids.filter((id) => paneAvailable(id));

  const allHits = () => paneList(ALL_PANES).reduce((n, id) => n + search.hitsIn(id), 0);
  const projectHits = () => (hasProject() ? paneList(PROJECT_PANES).reduce((n, id) => n + search.hitsIn(id), 0) : 0);

  const searchSubtitle = () => {
    const n = search.total();
    if (n === 0) return "";
    const word = n === 1 ? t("shell.settings.search.setting") : t("shell.settings.search.settings");
    const base = t("shell.settings.search.counts", { count: n, word, all: allHits() });
    return projectHits() > 0
      ? `${base}${t("shell.settings.search.projectCount", { count: projectHits(), name: projectName() })}`
      : base;
  };

  const bindSearch = (el: HTMLInputElement) => {
    searchInput = el;
    el.setAttribute("aria-label", t("shell.settings.search"));
    el.addEventListener("keydown", (e) => {
      // Esc clears the query first; a second Esc closes the panel.
      if (e.key === "Escape" && query()) {
        e.preventDefault();
        e.stopPropagation();
        setQuery("");
      } else if (e.key === "ArrowDown") {
        e.preventDefault();
        focusNav(0);
      }
    });
  };

  const focusNav = (index: number) => {
    const items = navItems();
    if (!items.length) return;
    const i = Math.max(0, Math.min(items.length - 1, index));
    items[i]!.focus();
  };

  const navItems = (): HTMLButtonElement[] =>
    nav ? [...nav.querySelectorAll<HTMLButtonElement>("button[data-settings-nav]:not(:disabled)")] : [];

  const onNavKeyDown = (e: KeyboardEvent) => {
    // Keys typed in the search field belong to the text (only its ArrowDown
    // jumps to the first page, handled by bindSearch). The nav only moves
    // focus when a page button itself has focus.
    if (!(e.target instanceof HTMLElement) || !e.target.closest("button[data-settings-nav]")) return;
    const items = navItems();
    const at = items.indexOf(document.activeElement as HTMLButtonElement);
    const last = items.length - 1;
    let next: number | null = null;
    if (e.key === "ArrowDown" || e.key === "ArrowRight") next = at < 0 ? 0 : at >= last ? 0 : at + 1;
    else if (e.key === "ArrowUp" || e.key === "ArrowLeft") next = at < 0 ? last : at <= 0 ? last : at - 1;
    else if (e.key === "Home") next = 0;
    else if (e.key === "End") next = last;
    if (next === null || next < 0) return;
    e.preventDefault();
    items[next]!.focus();
  };

  const onRootKeyDown = (e: KeyboardEvent) => {
    if (e.key !== "Escape" || e.defaultPrevented) return;
    if (query()) {
      e.preventDefault();
      e.stopPropagation();
      setQuery("");
      return;
    }
    e.preventDefault();
    e.stopPropagation();
    props.close();
  };

  const iconOnly = () => pane() === "shortcuts" && narrow() && !narrowSearch();

  const navButton = (id: PaneId): JSX.Element => {
    const spec = paneSpec(id);
    const hits = () => search.hitsIn(id);
    return (
      <button
        type="button"
        data-settings-nav={id}
        class={cx(
          s.navItem,
          !searching() && pane() === id && s.navItemSelected,
          searching() && hits() === 0 && s.dim,
        )}
        aria-label={spec.label}
        aria-current={!searching() && pane() === id ? "page" : undefined}
        title={iconOnly() ? spec.label : undefined}
        onClick={() => select(id)}
      >
        <span class={s.navIcon}>
          <Dynamic component={spec.icon} />
        </span>
        <span class={s.navLabel}>{spec.label}</span>
        <Show when={id === "general" && updateReady() && !searching()}>
          <span class={s.navDot} aria-hidden="true" />
        </Show>
        <Show when={searching() && hits() > 0}>
          <span class={s.navCount}>{hits()}</span>
        </Show>
      </button>
    );
  };

  const projectGroup = () => {
    if (iconOnly()) {
      return (
        <div class={s.navGroup} role="group" aria-label={t("shell.settings.group.thisProject")}>
          <Show when={hasProject()}>
            <div class={s.navGroupIcon} title={projectName()} aria-label={projectName()}>
              <CapIcon size={14} />
            </div>
          </Show>
          <For each={paneList(PROJECT_PANES)}>{navButton}</For>
        </div>
      );
    }
    return (
      <div class={s.navGroup} role="group" aria-label={t("shell.settings.group.thisProject")}>
        <div class={s.groupHead}>
          <span class={s.groupTitleProject}>{t("shell.settings.group.thisProject")}</span>
          <Show when={hasProject()}>
            <span class={s.groupSub}>{projectName()}</span>
          </Show>
        </div>
        <Show
          when={hasProject()}
          fallback={<div class={s.noProjectLine}>{t("shell.settings.noProject")}</div>}
        >
          <For each={paneList(PROJECT_PANES)}>{navButton}</For>
        </Show>
      </div>
    );
  };

  const headerTitle = () => (searching() ? t("shell.settings.searchTitle") : paneSpec(pane()).title);
  const searchBody = () => (
    <>
      {/* Panes stay mounted even with zero hits so the next query can find rows again. */}
      <div class={s.results} style={{ display: search.total() > 0 ? undefined : "none" }}>
        <section
          class={s.resultGroup}
          aria-label={t("shell.settings.group.all")}
          style={{ display: allHits() > 0 ? undefined : "none" }}
        >
          <div class={s.resultGroupTitle}>{t("shell.settings.group.all")}</div>
          <For each={paneList(ALL_PANES)}>{renderSearchPane}</For>
        </section>
        <div
          class={s.resultSeparator}
          role="separator"
          style={{ display: allHits() > 0 && projectHits() > 0 ? undefined : "none" }}
        />
        <Show when={hasProject()}>
          <section
            class={s.resultGroup}
            aria-label={t("shell.settings.search.thisProjectResults", { name: projectName() })}
            style={{ display: projectHits() > 0 ? undefined : "none" }}
          >
            <div class={cx(s.resultGroupTitle, s.resultGroupProject)}>
              {t("shell.settings.search.thisProjectResults", { name: projectName() })}
            </div>
            <For each={paneList(PROJECT_PANES)}>{renderSearchPane}</For>
          </section>
        </Show>
      </div>
      <Show when={search.total() === 0}>
        <div class={s.noResults} role="status">
          <div class={s.noResultsTitle}>{t("shell.settings.search.noResults", { query: query().trim() })}</div>
          <div class={s.noResultsText}>{t("shell.settings.search.noResultsHint")}</div>
        </div>
      </Show>
    </>
  );

  const renderSearchPane = (id: PaneId) => (
    <SPane id={id} label={paneSpec(id).label} keywords={PANE_KEYWORDS[id]}>
      <Show when={paneSpec(id).component}>
        {(c) => <Dynamic component={c()} />}
      </Show>
    </SPane>
  );

  return (
    <search.Provider>
      <div
        ref={root}
        class={cx(s.panel, pane() === "shortcuts" && narrow() && s.narrowShortcuts)}
        onKeyDown={onRootKeyDown}
        data-settings-pane={pane()}
      >
        <nav
          ref={nav}
          class={cx(s.nav, iconOnly() && s.navIconOnly)}
          aria-label={t("shell.settings.label")}
          onKeyDown={onNavKeyDown}
        >
          <Show
            when={!iconOnly()}
            fallback={
              <button
                type="button"
                class={s.navSearchButton}
                aria-label={t("shell.settings.search")}
                onClick={() => {
                  setNarrowSearch(true);
                  queueMicrotask(() => searchInput?.focus());
                }}
              >
                <Search size={14} />
              </button>
            }
          >
            <SearchField
              class={s.searchField}
              clearable
              placeholder={t("shell.settings.search")}
              value={query()}
              onInput={setQuery}
              inputRef={bindSearch}
            />
          </Show>
          <div class={s.navGroup} role="group" aria-label={t("shell.settings.group.all")}>
            <Show when={!iconOnly()}>
              <div class={s.groupHead}>
                <span class={s.groupTitle}>{t("shell.settings.group.all")}</span>
                <span class={s.groupSub}>{t("shell.settings.group.onThis", { computer: SCOPE_COMPUTER })}</span>
              </div>
            </Show>
            <For each={paneList(ALL_PANES)}>{navButton}</For>
          </div>
          <div class={s.navSeparator} role="separator" />
          {projectGroup()}
        </nav>
        <div ref={content} class={s.content} tabindex="-1" data-autofocus>
          <div class={cx(s.header, searching() && s.searchHeader)}>
            <h2 class={s.title}>{headerTitle()}</h2>
            <Show when={!searching()} fallback={
              <Show when={searchSubtitle()}>
                <p class={s.subtitle} role="status" aria-live="polite">
                  {searchSubtitle()}
                </p>
              </Show>
            }>
              <div class={cx(s.scope, isProjectPane(pane()) && s.scopeProject)}>
                <Show
                  when={isProjectPane(pane())}
                  fallback={
                    <>
                      <MonitorIcon size={14} class={s.scopeIcon} color="var(--c-text-3)" />
                      <span>
                        <strong>{t("shell.settings.scope.all")}</strong>{" "}
                        {t("shell.settings.scope.onComputer", { computer: SCOPE_COMPUTER })}
                      </span>
                    </>
                  }
                >
                  <CapIcon size={14} class={s.scopeIcon} color="var(--c-accent)" />
                  <span>
                    <strong class={s.scopeProjectStrong}>
                      {t("shell.settings.scope.onlyIn", { name: projectName() })}
                    </strong>{" "}
                    {t("shell.settings.scope.savedWithProject")}
                  </span>
                </Show>
              </div>
              <Show when={paneSpec(pane()).hint}>
                <p class={s.subtitle}>{paneSpec(pane()).hint}</p>
              </Show>
            </Show>
          </div>
          <div ref={body} class={cx(s.body, searching() && s.searchBody)}>
            <Show
              when={searching()}
              fallback={
                <Show when={pane()} keyed>
                  {(id) => (
                    <SPane id={id} label={paneSpec(id).label} keywords={PANE_KEYWORDS[id]}>
                      <Show
                        when={paneSpec(id).component}
                        fallback={<div class={s.noResultsText}>{t("shell.settings.noProject")}</div>}
                      >
                        {(c) => <Dynamic component={c()} />}
                      </Show>
                    </SPane>
                  )}
                </Show>
              }
            >
              {searchBody()}
            </Show>
          </div>
        </div>
      </div>
    </search.Provider>
  );
}

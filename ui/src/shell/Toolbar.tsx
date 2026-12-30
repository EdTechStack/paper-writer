import { createEffect, createMemo, createSignal, onCleanup, Show, type JSX } from "solid-js";
import { NavArrows } from "~/components/NavArrows";
import { TypeOut } from "~/components/TypeOut";
import { SidebarLeft } from "~/design/icons";
import { bindPress, move } from "~/design/motion";
import { createPresence } from "~/components/lib/presence";
import { t } from "~/i18n";
import { SHORTCUTS } from "~/shell/shortcuts";
import { projectsSubtitle } from "~/lib/format";
import { activeToolbar, type ToolbarConfig } from "./toolbarStore";
import { router, VIEW_LABEL, type HomeFilter, type Route } from "./router";
import { projectById, projects } from "./stores";
import { sidebarCollapsed, toggleSidebar } from "./ui";
import { TitlebarStart } from "./AppMenu";
import s from "./Toolbar.module.css";

const HOME_TITLE: Record<HomeFilter, string> = {
  all: t("shell.nav.allProjects"),
  theses: t("shell.nav.theses"),
  "papers-reports": t("shell.nav.papersReports"),
  archive: t("shell.nav.archive"),
  "all-papers": t("shell.nav.allPapers"),
  "all-notes": t("shell.nav.allNotes"),
};

/** Fallback title/subtitle when the view didn't call `useToolbar`. */
function defaultConfig(route: Route): ToolbarConfig {
  switch (route.kind) {
    case "home":
      return { title: HOME_TITLE[route.filter], subtitle: route.filter === "all" ? projectsSubtitle(projects.counts) : undefined };
    case "templates":
      return { title: t("shell.toolbar.templates") };
    case "project": {
      const p = projectById(route.projectId);
      return { title: VIEW_LABEL[route.view], subtitle: p?.short_title ?? p?.title };
    }
    case "reader":
      return { title: route.citekey };
    case "onboarding":
      return { title: "" };
    case "new-project":
      return { title: "" };
  }
}

/**
 * A5: toolbar actions enter from their own place with fade + scale 0.97→1
 * (snappy) and leave the same way. Kept mounted through the exit; neighbours
 * do not move until the exit finishes.
 */
function ToolbarActionSlot(props: { content: JSX.Element | undefined }) {
  const [last, setLast] = createSignal<JSX.Element | undefined>(props.content);
  createEffect(() => {
    if (props.content !== undefined && props.content !== null && props.content !== false) {
      setLast(() => props.content);
    }
  });
  const present = createPresence(() => !!props.content, {
    enter: (el) => move(el, { opacity: [0, 1], scale: [0.97, 1] }, "snappy"),
    exit: (el) => move(el, { opacity: 0, scale: 0.97 }, "snappy"),
  });
  return (
    <Show when={present.mounted()}>
      <div ref={present.ref} class={s.actionSlot}>
        {last()}
      </div>
    </Show>
  );
}

/**
 * Toolbar (52 px): [sidebar toggle + Back/Forward while collapsed] · title +
 * subtitle · trailing. With `layout`, a two-column grid mirrors the body:
 * list controls end at the list edge, `actions` at the inspector edge.
 */
/**
 * A subtitle types out again whenever the sidebar item changes: every route,
 * so the Projects home tabs (All Projects, Theses, …) count as tabs too.
 */
const routeKey = (route: Route) => JSON.stringify(route);

export function Toolbar() {
  const route = () => router.current();
  // One stable config object per render pass: reading a toolbar accessor twice
  // would build new JSX (and new component instances) each time.
  const config = createMemo((): ToolbarConfig => activeToolbar() ?? defaultConfig(route()));
  const home = () => route().kind === "home" || route().kind === "templates";
  const layout = () => config().layout;
  const columns = () => {
    const l = layout();
    if (!l) return undefined;
    return {
      "--tb-side": l.side ? `${l.side}px` : "0px",
      "--tb-gutter": `${l.gutter ?? 20}px`,
    } as JSX.CSSProperties;
  };
  // A4: title/subtitle cross-fade in place; the title column keeps its width.
  const heading = () => (
    <div class={s.title} data-tauri-drag-region>
      <h1 class={s.heading}>{config().title as JSX.Element}</h1>
      {/* Text subtitles type out once their data is known, on every tab
          switch (`replay` = the view); JSX subtitles (History) show as is. */}
      {/* A view that declares a subtitle keeps its line from the start (even
          while the data loads), so the title never jumps up when it arrives. */}
      <Show when={"subtitle" in config()}>
        <div class={s.subtitle}>
          <Show when={typeof config().subtitle !== "object" || config().subtitle === null} fallback={config().subtitle}>
            <TypeOut text={(config().subtitle as string | undefined) || ""} replay={routeKey(route())} />
          </Show>
          {config().subtitleAfter}
        </div>
      </Show>
    </div>
  );

  return (
    <div
      class={s.toolbar}
      classList={{
        [s.home!]: home(),
        [s.columnsMode!]: !!layout(),
        [s.collapsed!]: sidebarCollapsed(),
      }}
      data-tauri-drag-region
      data-toolbar
      style={config().gap ? { gap: `${config().gap}px` } : undefined}
    >
      <Show when={sidebarCollapsed()}>
        <TitlebarStart lights={s.lights!} large />
        <button
          ref={(el) => onCleanup(bindPress(el))}
          type="button"
          class={s.toggle}
          aria-label={SHORTCUTS["view.toggle-sidebar"] ? t("shell.sidebar.show", { sidebar: SHORTCUTS["view.toggle-sidebar"] ?? "" }) : t("shell.sidebar.showTitle")}
          title={t("shell.sidebar.showTitle")}
          onClick={toggleSidebar}
        >
          <SidebarLeft size={18} />
        </button>
        <NavArrows
          canBack={router.canBack()}
          canForward={router.canForward()}
          onBack={router.back}
          onForward={router.forward}
        />
      </Show>
      <Show
        when={layout()}
        fallback={
          <>
            {heading()}
            {config().trailing}
          </>
        }
      >
        <div class={s.columns} style={columns()} data-toolbar-columns>
          <div class={s.lead}>
            {heading()}
            {config().trailing}
          </div>
          <div class={s.actions}>
            <ToolbarActionSlot content={config().actions} />
          </div>
        </div>
      </Show>
    </div>
  );
}

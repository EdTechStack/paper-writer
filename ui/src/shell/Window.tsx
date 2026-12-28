import { createEffect, createMemo, on, Show, untrack, type JSX } from "solid-js";
import { Dynamic } from "solid-js/web";
import { EmptyState } from "~/components/EmptyState";
import { RecoveryBanners } from "~/features/recovery/Banners";
import { fadeTo, instantMotion, move, reducedMotion, setInstant, Swap, takeZoomSource, zoomFrom, type Hint, type SwapTransition } from "~/design/motion";
import {
  layoutFor,
  navigation,
  rememberZoomSource,
  router,
  takeZoomSourceFor,
  VIEW_LABEL,
  viewFor,
  viewKey,
  type Route,
} from "./router";
import { Sidebar } from "./Sidebar";
import { Toolbar } from "./Toolbar";
import { activeToolbar } from "./toolbarStore";
import { sidebarCollapsed } from "./ui";
import s from "./Window.module.css";

const LATER: Record<string, string> = {
  home: "Issue 1 (projects home, 00B)",
  templates: "Issue 1 (templates gallery, 00D)",
  onboarding: "Issue 1 (onboarding, 11A–11G)",
  "new-project": "Issue 11 (New Project, 18F–18K)",
  reader: "Issue 3 (reader)",
  library: "Issue 3",
  reading: "Issue 3",
  notes: "Issue 3",
  citations: "Issue 3",
  manuscript: "Issue 2",
  frontmatter: "Issue 2",
  export: "Issue 2",
  history: "Issue 4",
};

/** Placeholder for unbuilt views: "Coming in a later step" in dev, empty in production. */
export function ComingLater(props: { route: Route }) {
  const key = () => (props.route.kind === "project" ? props.route.view : props.route.kind);
  const name = () =>
    props.route.kind === "project"
      ? VIEW_LABEL[props.route.view]
      : ({ home: "The projects home", templates: "The templates gallery", onboarding: "Onboarding", reader: "The reader" } as Record<string, string>)[key()];
  return (
    <Show when={import.meta.env.DEV}>
      {/* eslint-disable-next-line local/no-literal-string -- dev-only placeholder */}
      <EmptyState title="Coming in a later step" message={`${name()} is built in ${LATER[key()] ?? "a later issue"}.`} />
    </Show>
  );
}

/** Renders the registered view for the current route (or the placeholder). */
export function RouteOutlet() {
  const route = () => router.current();
  // View identity, as `<Dynamic>` had it before: a route change within the same
  // view (project switch, Reader Paper ⇄ Highlights) updates the mounted view
  // instead of remounting it.
  const key = () => viewKey(route());

  /** A3 reverse target must still be in the new view and visible on screen. */
  const onScreen = (el: Element) => {
    if (!el.isConnected) return false;
    const r = el.getBoundingClientRect();
    return r.bottom > 0 && r.top < window.innerHeight && r.right > 0 && r.left < window.innerWidth;
  };

  // A1: area switch rises y 4. A2: Back from −12, Forward from +12.
  // A3: a marked row/card zooms the new view; Back shrinks the leaving view
  // back into the remembered row when it is still on screen, else falls back.
  // A view that hides the shell toolbar draws its own header in the toolbar
  // band (Notes, Document Settings). The band never moves, so such a view gets
  // no slide (read once it has mounted and registered its toolbar).
  const unlessOwnBand = (hint: Hint) => () => (activeToolbar()?.hidden ? undefined : hint);

  const transition = (): SwapTransition => {
    const nav = navigation();
    const source = takeZoomSource();
    if (source) {
      rememberZoomSource(nav.from, source);
      return { zoomFrom: source.rect };
    }
    if (nav.kind === "back") {
      const stored = takeZoomSourceFor(nav.to);
      if (stored && onScreen(stored.el)) return { zoomTo: stored.rect };
      return { from: unlessOwnBand({ x: -12 }) };
    }
    if (nav.kind === "forward") return { from: unlessOwnBand({ x: 12 }) };
    return { from: unlessOwnBand({ y: 4 }) };
  };

  // Window ⇄ bare layout (e.g. Library → Reader) mounts a fresh outlet, whose
  // Swap has no previous view: enter it here (A3 zoom if a row was marked,
  // else the A1/A2 hint). App start (no navigation yet) does not animate.
  const enterFresh = (el: HTMLElement) => {
    const nav = untrack(navigation);
    if (instantMotion() || nav.from === nav.to) return;
    const source = takeZoomSource();
    if (source) {
      rememberZoomSource(nav.from, source);
      zoomFrom(el, source.rect);
      return;
    }
    const hint = nav.kind === "back" ? { x: -12 } : nav.kind === "forward" ? { x: 12 } : { y: 4 };
    if (reducedMotion()) {
      fadeTo(el, { opacity: [0, 1] }, "base");
      return;
    }
    // Like a tab switch: shown at once, only the small slide moves.
    setInstant(el, { x: hint.x ?? 0, y: hint.y ?? 0 });
    move(el, { x: 0, y: 0 }, "snappy");
  };

  // A source marked for a navigation that did not swap views (same view) is
  // stale after this frame; never let it zoom an unrelated later navigation.
  createEffect(on(route, () => void takeZoomSource(), { defer: true }));

  return (
    <Swap key={key()} ghost={false} fadeIn={false} spring="snappy" transition={transition} class={s.route} ref={(el) => queueMicrotask(() => enterFresh(el))}>
      {(view) => {
        // This entry's own view and route. Once the key moves on, the entry is
        // leaving (its copy is already on screen) and keeps its last route:
        // re-rendering it with the next view's route mounted that view twice,
        // and the leaving copy's cleanup then blanked the real one.
        const own = createMemo<Route>((last) => (viewKey(route()) === view ? route() : last), untrack(route));
        return <Dynamic component={viewFor(own()) ?? ComingLater} route={own()} />;
      }}
    </Swap>
  );
}

/**
 * Window layout (overview §7.4): 8 px inset, 244 px sidebar card + main
 * column (toolbar + content). Collapsing the sidebar is a transform-based
 * reveal: the layout commits once, then sidebar and main slide with
 * `spring.default` from where they were (never animating widths).
 */
export function Window(props: { children?: JSX.Element }) {
  let sidebar!: HTMLDivElement;
  let frame!: HTMLDivElement;
  const route = () => router.current();

  // A7: one value, `--sb-w` on the window, springs between 0 and the card's
  // width and drives everything (CSS in `.sliding`): the slot width (the main
  // column reflows with it, allowed layout animation), the card's slide, and a
  // small swing of the main column when the spring overshoots. Opening
  // overshoots right, closing overshoots past the left edge; both bounce a bit.
  createEffect(
    on(
      sidebarCollapsed,
      (collapsed) => {
        if (!sidebar || !frame) return;
        sidebar.classList.remove(s.hidden!);
        const w = (sidebar.firstElementChild as HTMLElement | null)?.offsetWidth || 244;
        frame.style.setProperty("--sb-full", `${w}px`);
        if (!frame.classList.contains(s.sliding!)) {
          // Start from rest; mid-flight reversals continue from the current value.
          frame.style.setProperty("--sb-w", collapsed ? `${w}px` : "0px");
          if (!collapsed) setInstant(sidebar, { opacity: 0 });
          frame.classList.add(s.sliding!);
        }
        const settle = () => {
          if (sidebarCollapsed() !== collapsed) return;
          frame.classList.remove(s.sliding!);
          frame.style.removeProperty("--sb-w");
          if (collapsed) sidebar.classList.add(s.hidden!);
        };
        move(frame, { "--sb-w": collapsed ? "0px" : `${w}px` } as never, "sidebar").finished.then(settle, settle);
        move(sidebar, { opacity: collapsed ? 0 : 1 }, "sidebar");
      },
      { defer: true },
    ),
  );

  return (
    <Show when={layoutFor(route()) === "window"} fallback={<div class={s.bare}>{props.children ?? <RouteOutlet />}</div>}>
      <div ref={frame} class={s.window}>
        <div ref={sidebar} class={s.sidebarSlot}>
          <Sidebar />
        </div>
        <div class={s.main}>
          <Show when={!activeToolbar()?.hidden || sidebarCollapsed()}>
            <Toolbar />
          </Show>
          <main class={s.content}>
            <RecoveryBanners />
            {props.children ?? <RouteOutlet />}
          </main>
        </div>
      </div>
    </Show>
  );
}

/**
 * Stand-alone preview window (Issue 2b §B5, Paper 03C `M1P-0`): only the
 * preview: toolbar ("Preview — Master's Thesis" + "Live · compiled in 38 ms ·
 * page 23 of 42"), the page canvas and the page pill with zoom. No sidebar,
 * document bar or editor.
 *
 * The webview loads the app with `#preview-window=<projectId>` and `main.tsx`
 * calls `mountPreviewWindow` instead of the shell. The window follows the main
 * window's write session (no second `write_open`, see `followWriteSession`) and
 * talks to the main window only through typed events:
 *   `write://cursor` (main → here) draws the cursor-sync bar,
 *   `write://reveal` (here → main) opens a click's source in the main window.
 */
import { createMemo, createResource, createSignal, onCleanup, onMount, Show } from "solid-js";
import { render } from "solid-js/web";
import { call, commands, events, inTauri, type PreviewWindowState } from "~/ipc/client";
import { t } from "~/i18n";
import { isMac } from "~/lib/platform";
import { KIND_LABEL } from "~/lib/format";
import { projectById, projects, refetchProjects } from "~/shell/stores";
import { setCursorSync, setEditorNav } from "~/features/write/seams";
import { followWriteSession, writeSession } from "~/features/write/session";
import { PreviewPane } from "./PreviewPane";
import s from "./window.module.css";

export type PreviewWindowProps = {
  projectId: string;
  /** Persist zoom with `preview_window_state_set` (off for the 03C deep link in the main window). */
  persist?: boolean;
};

/** Toolbar subtitle: "Live · compiled in 38 ms · page 23 of 42". */
export function previewStatus(c: { duration_ms: number; stale: boolean; ok: boolean } | null, page: number, total: number): string {
  if (!c) return t("preview.compiling");
  const where = total ? ` · ${t("preview.pageOfShort", { page: page + 1, total })}` : "";
  if (c.stale || !c.ok) return `${t("preview.stale")}${where}`;
  return `${t("preview.live", { ms: Math.round(c.duration_ms) })}${where}`;
}

/** This window's frame in logical px (saved together with the zoom). */
async function currentFrame(): Promise<Omit<PreviewWindowState, "zoom">> {
  const fallback = { x: null, y: null, width: window.innerWidth, height: window.innerHeight };
  try {
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    const w = getCurrentWindow();
    const k = await w.scaleFactor();
    const [pos, size] = await Promise.all([w.outerPosition(), w.innerSize()]);
    return { x: pos.x / k, y: pos.y / k, width: size.width / k, height: size.height / k };
  } catch {
    return fallback;
  }
}

/** The page the (last mounted) preview window shows, 0-based (03C deep link). */
const [windowPage, setWindowPage] = createSignal(0);
export { windowPage };

export function PreviewWindow(props: PreviewWindowProps) {
  const session = createMemo(() => writeSession(props.projectId));
  const compile = () => session().compile();
  const [page, setPageSignal] = createSignal(0);
  const setPage = (p: number) => {
    setPageSignal(p);
    setWindowPage(p);
  };

  onMount(() => {
    if (!projects.loaded) void refetchProjects();
  });
  const title = () => {
    const p = projectById(props.projectId);
    return t("preview.windowTitle", { kind: p ? KIND_LABEL[p.kind] : "Thesis" });
  };

  // Saved zoom (per project); the pane mounts once it is known.
  const [saved] = createResource(
    () => props.projectId,
    async (pid): Promise<PreviewWindowState | null> => {
      if (props.persist === false) return null;
      const r = await call(commands.previewWindowStateGet(pid));
      return r.ok ? r.data : null;
    },
  );

  let zoomTimer: ReturnType<typeof setTimeout> | undefined;
  const persistZoom = (zoom: number | null) => {
    if (props.persist === false || !inTauri) return;
    clearTimeout(zoomTimer);
    zoomTimer = setTimeout(async () => {
      await call(commands.previewWindowStateSet(props.projectId, { ...(await currentFrame()), zoom }));
    }, 400);
  };
  onCleanup(() => clearTimeout(zoomTimer));

  return (
    <div class={s.window} role="region" aria-label={title()}>
      <div class={s.toolbar} role="toolbar" aria-label={t("preview.title")} data-tauri-drag-region>
        {/* Native traffic lights sit here (`TRAFFIC_LIGHTS` in platform.ts). */}
        {isMac && <div class={s.lights} data-tauri-drag-region />}
        <div class={s.title} data-tauri-drag-region>
          <h1 class={s.heading} data-tauri-drag-region>
            {title()}
          </h1>
          <span class={s.subtitle} data-tauri-drag-region>
            {previewStatus(compile(), page(), compile()?.pages.length ?? 0)}
          </span>
        </div>
      </div>
      <div class={s.body}>
        <Show when={!saved.loading}>
          <PreviewPane
            projectId={props.projectId}
            variant="window"
            initialZoom={saved()?.zoom ?? 1}
            onZoomChange={persistZoom}
            onPageChange={setPage}
          />
        </Show>
      </div>
    </div>
  );
}

/**
 * Boot the preview window webview: follow the session, bridge cursor sync and
 * click-to-source to the main window, keep keyboard focus on the canvas.
 */
export function mountPreviewWindow(root: HTMLElement, projectId: string) {
  followWriteSession(projectId);
  if (inTauri) {
    void events.writeCursor.listen((e) => {
      const c = e.payload;
      if (c.project_id === projectId) setCursorSync({ projectId, path: c.path, offset: c.offset });
    });
    // Click to source: the main window opens the file and comes to the front.
    setEditorNav({
      open: (t) => {
        if (t.offset === undefined) return;
        void events.writeReveal.emit({ project_id: projectId, path: t.path, offset: t.offset, flash: !!t.flash });
      },
    });
  }
  // Keys pressed while nothing is focused (window just activated) go to the canvas.
  const canvas = () => root.querySelector<HTMLElement>('[aria-label="Preview"]');
  window.addEventListener("focus", () => {
    if (!document.activeElement || document.activeElement === document.body) canvas()?.focus({ preventScroll: true });
  });
  document.addEventListener("keydown", (e) => {
    const c = canvas();
    if (e.target !== document.body || !c) return;
    c.focus({ preventScroll: true });
    const copy = new KeyboardEvent("keydown", e);
    c.dispatchEvent(copy);
    if (copy.defaultPrevented) e.preventDefault();
  });
  return render(() => <PreviewWindow projectId={projectId} />, root);
}

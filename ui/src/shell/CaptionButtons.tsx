/**
 * Window buttons off the Mac (16A; Linux 17A): minimize, maximize/restore, close.
 * The window has no frame, so the page draws them; one set per window, above
 * everything else on the page.
 *
 * Linux follows the desktop's `gtk-decoration-layout` (left, right or split),
 * with 24 px circles in 34 px click areas, grey close and desktop double-click
 * / right-click behaviour (`caption.rs`). Windows keeps its Windows 11 look and
 * Snap Layouts native button.
 */
import { createSignal, For, onCleanup, onMount, Show } from "solid-js";
import { render } from "solid-js/web";
import { cx } from "~/components/lib/overlay";
import { t } from "~/i18n";
import { call, commands, events, inTauri } from "~/ipc/client";
import { isLinux, isWindows } from "~/lib/platform";
import { registerAction } from "./actions";
import { captionGroups, isDragRegionPath, layout } from "./captionLayout";
import s from "./CaptionButtons.module.css";

type Which = "minimize" | "maximize" | "close";
type GlyphName = Which | "restore";
const GLYPH: Record<GlyphName, string> = {
  minimize: "M0 5.5h10",
  maximize: "M2 .5h6A1.5 1.5 0 0 1 9.5 2v6A1.5 1.5 0 0 1 8 9.5H2A1.5 1.5 0 0 1 .5 8V2A1.5 1.5 0 0 1 2 .5z",
  restore:
    "M2 2.5h4A1.5 1.5 0 0 1 7.5 4v4A1.5 1.5 0 0 1 6 9.5H2A1.5 1.5 0 0 1 .5 8V4A1.5 1.5 0 0 1 2 2.5zM3 .5h4.5a2 2 0 0 1 2 2V7",
  close: "M.5.5l9 9M9.5.5l-9 9",
};

function Glyph(props: { path: string }) {
  return (
    <svg width="10" height="10" viewBox="0 0 10 10" fill="none" stroke="currentColor" stroke-linecap="round" aria-hidden="true">
      <path d={props.path} />
    </svg>
  );
}

/** 17A: 10 × 10 glyphs in an 8 × 8 viewBox, 1.5 px round stroke. */
function LinuxGlyph(props: { id: GlyphName }) {
  return (
    <svg width="10" height="10" viewBox="0 0 8 8" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linecap="round" aria-hidden="true">
      {props.id === "minimize" && <path d="M1 4.5h6" />}
      {props.id === "maximize" && <rect x="1" y="1" width="6" height="6" rx="1.2" />}
      {props.id === "restore" && (
        <>
          <path d="M2.9 1.1h3a1 1 0 0 1 1 1v3" />
          <rect x="1.1" y="2.9" width="4" height="4" rx="1" />
        </>
      )}
      {props.id === "close" && <path d="M1.2 1.2l5.6 5.6M6.8 1.2L1.2 6.8" />}
    </svg>
  );
}

function glyphButton(id: Which, restore: boolean) {
  if (isLinux) {
    const name: GlyphName = id === "maximize" ? (restore ? "restore" : "maximize") : id;
    return <LinuxGlyph id={name} />;
  }
  return <Glyph path={GLYPH[id === "maximize" ? (restore ? "restore" : "maximize") : id]} />;
}

/** Only the picture: the small windows drawn on the 16G deep links (and Linux stages). */
export function CaptionDrawing(props: { closeOnly?: boolean }) {
  return (
    <Show
      when={isLinux}
      fallback={
        <div class={cx(s.caption, s.drawn)} aria-hidden="true">
          <For each={props.closeOnly ? (["close"] as const) : (["minimize", "maximize", "close"] as const)}>
            {(id) => (
              <span class={s.button}>
                <Glyph path={GLYPH[id]} />
              </span>
            )}
          </For>
        </div>
      }
    >
      <For each={captionGroups(layout(), !!props.closeOnly)}>
        {(group) => (
          <div class={cx(s.caption, s.drawn, s.linux)} data-side={group.side} aria-hidden="true">
            <For each={group.buttons}>
              {(id) => (
                <span class={s.button}>
                  <span class={s.circle}>{glyphButton(id, false)}</span>
                </span>
              )}
            </For>
          </div>
        )}
      </For>
    </Show>
  );
}

async function currentWindow() {
  return (await import("@tauri-apps/api/window")).getCurrentWindow();
}

export function CaptionButtons(props: { closeOnly?: boolean }) {
  const [maximized, setMaximized] = createSignal(false);
  const [fullScreen, setFullScreen] = createSignal(false);
  const [active, setActive] = createSignal(true);
  const [windowState, setWindowState] = createSignal<"normal" | "tiled" | "maximized" | "fullscreen">("normal");
  /** What the native button over the maximize button reports. */
  const [native, setNative] = createSignal<"none" | "hover" | "pressed">("none");
  let maximizeButton: HTMLButtonElement | undefined;

  const minimize = async () => (await currentWindow()).minimize();
  const close = async () => (await currentWindow()).close();
  const maximize = async () => {
    const win = await currentWindow();
    if (fullScreen()) await win.setFullscreen(false);
    else await win.toggleMaximize();
  };
  const run: Record<Which, () => Promise<void>> = { minimize, maximize, close };
  const press = (id: Which) => inTauri && void run[id]();

  onMount(() => {
    onCleanup(registerAction("window.minimize", () => press("minimize")));
    onCleanup(registerAction("window.maximize", () => press("maximize")));
    if (!inTauri) return;
    const cleanups: Array<() => void> = [];
    onCleanup(() => cleanups.forEach((f) => f()));

    if (isLinux) {
      // Tauri's drag script maximizes on every double click and starts a move drag on
      // the first click, which can swallow the second click. Drag after a small move
      // instead and follow the desktop's own double-click setting.
      let pressed: { x: number; y: number } | null = null;
      const onMouseDown = (e: MouseEvent) => {
        if (e.button !== 0 || !isDragRegionPath(e.composedPath())) return;
        e.preventDefault();
        e.stopImmediatePropagation();
        if (e.detail === 2) {
          pressed = null;
          void call(commands.captionDoubleClick());
        } else if (e.detail === 1) {
          pressed = { x: e.clientX, y: e.clientY };
        }
      };
      const onMouseMove = (e: MouseEvent) => {
        if (!pressed) return;
        if ((e.buttons & 1) === 0) {
          pressed = null;
          return;
        }
        if (Math.hypot(e.clientX - pressed.x, e.clientY - pressed.y) < 3) return;
        pressed = null;
        void currentWindow().then((w) => w.startDragging());
      };
      const onMouseUp = () => {
        pressed = null;
      };
      // Right click on a drag region asks GTK for the window menu (Wayland/X11 if offered).
      const onContextMenu = (e: MouseEvent) => {
        if (!isDragRegionPath(e.composedPath())) return;
        e.preventDefault();
        e.stopPropagation();
        void call(commands.captionWindowMenu(e.clientX, e.clientY));
      };
      document.addEventListener("mousedown", onMouseDown, true);
      document.addEventListener("mousemove", onMouseMove, true);
      document.addEventListener("mouseup", onMouseUp, true);
      document.addEventListener("contextmenu", onContextMenu, true);
      cleanups.push(() => document.removeEventListener("mousedown", onMouseDown, true));
      cleanups.push(() => document.removeEventListener("mousemove", onMouseMove, true));
      cleanups.push(() => document.removeEventListener("mouseup", onMouseUp, true));
      cleanups.push(() => document.removeEventListener("contextmenu", onContextMenu, true));
    }

    const placeNativeButton = () => {
      if (!isWindows || !maximizeButton) return;
      const r = maximizeButton.getBoundingClientRect();
      const scale = window.devicePixelRatio;
      void commands.captionPlace({
        x: Math.round(r.left * scale),
        y: Math.round(r.top * scale),
        width: Math.round(r.width * scale),
        height: Math.round(r.height * scale),
      });
    };
    void currentWindow().then(async (win) => {
      const refresh = async () => {
        const isMax = await win.isMaximized();
        const isFull = await win.isFullscreen();
        setMaximized(isMax);
        setFullScreen(isFull);
        placeNativeButton();
        if (isLinux) {
          const r = await call(commands.captionWindowState());
          const state = r.ok ? r.data : { maximized: isMax, tiled: false, fullscreen: isFull };
          // Some desktops report a maximized window as tiled too: maximized wins (no edge line).
          const next = state.fullscreen ? "fullscreen" : state.maximized ? "maximized" : state.tiled ? "tiled" : "normal";
          setWindowState(next);
          document.documentElement.dataset.windowState = next;
        }
      };
      cleanups.push(await win.onResized(() => void refresh()));
      cleanups.push(await win.onFocusChanged((e) => setActive(e.payload)));
      if (isWindows && !props.closeOnly) {
        cleanups.push(
          await events.windowCaption(win).listen(({ payload }) => {
            if (payload.state === "click") press("maximize");
            else setNative(payload.state);
          }),
        );
      }
      await refresh();
    });
    // The UI zoom moves the button without a window resize.
    if (maximizeButton) {
      const watch = new ResizeObserver(placeNativeButton);
      watch.observe(maximizeButton);
      cleanups.push(() => watch.disconnect());
    }
  });

  const middleLabel = () =>
    fullScreen() ? t("menu.caption.exitFullScreen") : maximized() ? t("menu.caption.restore") : t("menu.caption.maximize");

  const button = (id: Which, label: () => string) => (
    <button
      ref={(el) => id === "maximize" && (maximizeButton = el)}
      type="button"
      class={cx(s.button, id === "close" && s.close)}
      data-native={id === "maximize" ? native() : undefined}
      aria-label={label()}
      onMouseDown={(e) => e.preventDefault()}
      onClick={() => press(id)}
    >
      {isLinux ? (
        <span class={s.circle}>{glyphButton(id, maximized() || fullScreen())}</span>
      ) : (
        glyphButton(id, maximized() || fullScreen())
      )}
    </button>
  );

  const groups = () => {
    if (isLinux) return captionGroups(layout(), !!props.closeOnly);
    const buttons: Which[] = props.closeOnly ? ["close"] : ["minimize", "maximize", "close"];
    return [{ side: "right" as const, buttons }];
  };
  const corner = () => windowState() === "maximized" || windowState() === "tiled";

  return (
    <For each={groups()}>
      {(group) => (
        <div
          class={cx(s.caption, isLinux && s.linux)}
          classList={{
            [s.inactive!]: !active(),
            [s.corner!]: isLinux && corner(),
          }}
          data-side={isLinux ? group.side : undefined}
          role="group"
          aria-label={t("menu.caption.label")}
          data-window-buttons
        >
          <For each={group.buttons}>
            {(id) =>
              id === "close"
                ? button("close", () => t("menu.caption.close"))
                : id === "minimize"
                  ? button("minimize", () => t("menu.caption.minimize"))
                  : button("maximize", middleLabel)
            }
          </For>
        </div>
      )}
    </For>
  );
}

/** Its own root after the app's, so the buttons are last in the tab order. */
export function mountCaptionButtons(closeOnly: boolean) {
  const host = document.createElement("div");
  document.body.append(host);
  render(() => <CaptionButtons closeOnly={closeOnly} />, host);
}

/** For the small windows, which have no shell keyboard. */
export function closeWindowOnCtrlW() {
  window.addEventListener("keydown", (e) => {
    if (!e.ctrlKey || e.altKey || e.shiftKey || e.key.toLowerCase() !== "w") return;
    e.preventDefault();
    if (inTauri) void currentWindow().then((w) => w.close());
  });
}

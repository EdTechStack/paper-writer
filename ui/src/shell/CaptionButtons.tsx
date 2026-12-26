/**
 * Window buttons off the Mac (16A): minimize, maximize/restore, close. The window has no
 * frame, so the page draws them; one set per window, above everything else on the page.
 *
 * Windows 11 shows its Snap Layouts only for a native maximize button. Rust puts a
 * transparent one exactly over ours (`caption.rs`) and reports hover, press and click.
 */
import { createSignal, For, onCleanup, onMount } from "solid-js";
import { render } from "solid-js/web";
import { cx } from "~/components/lib/overlay";
import { t } from "~/i18n";
import { commands, events, inTauri } from "~/ipc/client";
import { isWindows } from "~/lib/platform";
import { registerAction } from "./actions";
import s from "./CaptionButtons.module.css";

type Which = "minimize" | "maximize" | "close";
const GLYPH = {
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

/** Only the picture: the small windows drawn on the 16G deep links. */
export function CaptionDrawing(props: { closeOnly?: boolean }) {
  return (
    <div class={cx(s.caption, s.drawn)} aria-hidden="true">
      <For each={props.closeOnly ? (["close"] as const) : (["minimize", "maximize", "close"] as const)}>
        {(id) => (
          <span class={s.button}>
            <Glyph path={GLYPH[id]} />
          </span>
        )}
      </For>
    </div>
  );
}

async function currentWindow() {
  return (await import("@tauri-apps/api/window")).getCurrentWindow();
}

export function CaptionButtons(props: { closeOnly?: boolean }) {
  const [maximized, setMaximized] = createSignal(false);
  const [fullScreen, setFullScreen] = createSignal(false);
  const [active, setActive] = createSignal(true);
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
        setMaximized(await win.isMaximized());
        setFullScreen(await win.isFullscreen());
        placeNativeButton();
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

  const button = (id: Which, label: () => string, glyph: () => string) => (
    <button
      ref={(el) => id === "maximize" && (maximizeButton = el)}
      type="button"
      class={cx(s.button, id === "close" && s.close)}
      data-native={id === "maximize" ? native() : undefined}
      aria-label={label()}
      onMouseDown={(e) => e.preventDefault()}
      onClick={() => press(id)}
    >
      <Glyph path={glyph()} />
    </button>
  );

  return (
    <div class={s.caption} classList={{ [s.inactive!]: !active() }} role="group" aria-label={t("menu.caption.label")} data-window-buttons>
      {!props.closeOnly && button("minimize", () => t("menu.caption.minimize"), () => GLYPH.minimize)}
      {!props.closeOnly && button("maximize", middleLabel, () => (maximized() || fullScreen() ? GLYPH.restore : GLYPH.maximize))}
      {button("close", () => t("menu.caption.close"), () => GLYPH.close)}
    </div>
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

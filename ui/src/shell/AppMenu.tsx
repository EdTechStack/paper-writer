/** The app menu button off the Mac (16C): it stands where the Mac has its traffic lights. */
import { createEffect, createSignal, onCleanup, onMount, Show, untrack } from "solid-js";
import { Menu, type MenuEntry } from "~/components/Menu";
import { Popover } from "~/components/Popover";
import { bindPress } from "~/design/motion";
import { t } from "~/i18n";
import { isMac } from "~/lib/platform";
import { dispatch } from "./actions";
import { appMenuEntries } from "./menuModel";
import { cx } from "~/components/lib/overlay";
import s from "./AppMenu.module.css";

/** Deep link 16C: opens the menu with this submenu. */
const [screen, openAppMenu] = createSignal<string>();
export { openAppMenu };

export function AppMenu(props: { /** 28 px, in a toolbar (the sidebar has a 22 px one). */ large?: boolean }) {
  let button!: HTMLButtonElement;
  const [entries, setEntries] = createSignal<MenuEntry[] | null>(null);
  /** Edit items act on what had the focus before the menu took it. */
  let focused: HTMLElement | null = null;

  const open = () => {
    focused = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    setEntries(appMenuEntries());
  };
  const close = () => setEntries(null);
  const toggle = () => (entries() ? close() : open());
  const run = (id: string) => {
    close();
    focused?.focus({ preventScroll: true });
    dispatch(id);
  };

  createEffect(() => screen() && untrack(open));

  onMount(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.code !== "F10" || e.shiftKey || e.ctrlKey || e.altKey) return;
      e.preventDefault();
      toggle();
    };
    window.addEventListener("keydown", onKey);
    onCleanup(() => window.removeEventListener("keydown", onKey));
    onCleanup(bindPress(button));
  });

  return (
    <>
      <button
        ref={button}
        type="button"
        class={cx(s.button, props.large && s.large, !!entries() && s.open)}
        aria-label={t("menu.label")}
        title={t("menu.label")}
        aria-haspopup="menu"
        aria-expanded={!!entries()}
        onMouseDown={(e) => e.preventDefault()}
        onClick={toggle}
      >
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true">
          <path d="M4 7h16M4 12h16M4 17h16" />
        </svg>
      </button>
      <Popover
        open={!!entries()}
        onClose={close}
        anchor={() => button}
        placement="bottom-start"
        offset={6}
        width={200}
        material="menu"
        role="menu"
        label={t("menu.label")}
        class={s.menu}
      >
        <Menu items={entries() ?? []} label={t("menu.label")} onSelect={run} onClose={close} openSubmenu={screen()} />
      </Popover>
    </>
  );
}

/** What stands at the left end of a title bar: room for the traffic lights, or the app menu. */
export function TitlebarStart(props: { /** Class of the traffic-light spacer. */ lights: string; large?: boolean }) {
  return (
    <Show when={!isMac} fallback={<div class={props.lights} data-tauri-drag-region />}>
      <AppMenu large={props.large} />
    </Show>
  );
}

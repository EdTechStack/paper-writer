/** Highlights menu: narrow panel under the nav label with the seven short highlight links. */
import { For, Show, createSignal, onCleanup, onMount } from "solid-js";
import { requestHighlight, scrollToSection } from "~/lib/page-events";
import {
  announceMenuOpen,
  HIGHLIGHT_ITEMS,
  menuKeyAction,
  onOtherMenuOpen,
  triggerKeyAction,
  type HighlightMenuItem,
} from "./menu-state";
import styles from "./HighlightsMenu.module.css";

const OPEN_DELAY_MS = 120;
const CLOSE_DELAY_MS = 160;

export default function HighlightsMenu(props: { base: string; landing: boolean }) {
  const [open, setOpen] = createSignal(false);
  const [pinned, setPinned] = createSignal(false);
  const [active, setActive] = createSignal(0);

  let root: HTMLDivElement | undefined;
  let trigger: HTMLButtonElement | undefined;
  const itemEls: HTMLAnchorElement[] = [];
  let openTimer: number | undefined;
  let closeTimer: number | undefined;

  const clearOpen = () => {
    if (openTimer !== undefined) window.clearTimeout(openTimer);
    openTimer = undefined;
  };
  const clearClose = () => {
    if (closeTimer !== undefined) window.clearTimeout(closeTimer);
    closeTimer = undefined;
  };

  function close(returnFocus: boolean) {
    clearOpen();
    clearClose();
    setOpen(false);
    setPinned(false);
    if (returnFocus) trigger?.focus();
  }

  function focusActive() {
    requestAnimationFrame(() => itemEls[active()]?.focus());
  }

  function scheduleOpen() {
    clearClose();
    if (open() || openTimer !== undefined) return;
    openTimer = window.setTimeout(() => {
      openTimer = undefined;
      if (!open()) {
        setActive(0);
        setOpen(true);
        setPinned(false);
        announceMenuOpen("highlights");
      }
    }, OPEN_DELAY_MS);
  }

  function scheduleClose() {
    clearOpen();
    if (!open() || pinned()) return;
    clearClose();
    closeTimer = window.setTimeout(() => {
      closeTimer = undefined;
      if (!pinned()) close(false);
    }, CLOSE_DELAY_MS);
  }

  function onTriggerClick(event: MouseEvent) {
    clearOpen();
    clearClose();
    if (open() && pinned()) {
      close(false);
      return;
    }
    setActive(0);
    setPinned(true);
    if (!open()) {
      setOpen(true);
      announceMenuOpen("highlights");
    }
    if (event.detail === 0) focusActive();
  }

  function onTriggerKeyDown(event: KeyboardEvent) {
    const action = triggerKeyAction(event.key, open());
    if (!action) return;
    event.preventDefault();
    if (action === "open") {
      clearOpen();
      clearClose();
      setActive(0);
      setPinned(true);
      setOpen(true);
      announceMenuOpen("highlights");
      focusActive();
    } else {
      close(true);
    }
  }

  function onItemKeyDown(event: KeyboardEvent, index: number) {
    const action = menuKeyAction(event.key, index, HIGHLIGHT_ITEMS.length);
    if (!action) return;
    event.preventDefault();
    if (action.close) {
      event.stopPropagation();
      close(true);
      return;
    }
    setActive(action.index);
    itemEls[action.index]?.focus();
  }

  function onItemClick(event: MouseEvent, item: HighlightMenuItem) {
    if (!props.landing) {
      close(false);
      return;
    }
    if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey || event.button !== 0) return;
    event.preventDefault();
    close(false);
    scrollToSection("highlights");
    requestHighlight(item.card);
  }

  function onRootKeyDown(event: KeyboardEvent) {
    if (event.key === "Escape" && open()) {
      event.preventDefault();
      close(true);
    }
  }

  function onDocumentPointerDown(event: PointerEvent) {
    if (!open()) return;
    const target = event.target as Node | null;
    if (root && target && !root.contains(target)) close(false);
  }

  function onFocusOut(event: FocusEvent) {
    const next = event.relatedTarget as Node | null;
    if (open() && next && root && !root.contains(next)) close(false);
  }

  onMount(() => {
    const offOtherMenu = onOtherMenuOpen("highlights", () => close(false));
    document.addEventListener("pointerdown", onDocumentPointerDown, true);
    onCleanup(() => {
      offOtherMenu();
      document.removeEventListener("pointerdown", onDocumentPointerDown, true);
    });
  });

  return (
    <div
      class={styles.menuRoot}
      ref={root}
      onPointerEnter={(event) => {
        if (event.pointerType !== "touch") scheduleOpen();
      }}
      onPointerLeave={(event) => {
        if (event.pointerType !== "touch") scheduleClose();
      }}
      onKeyDown={onRootKeyDown}
      onFocusOut={onFocusOut}
    >
      <button
        type="button"
        ref={trigger}
        class={styles.trigger}
        aria-haspopup="dialog"
        aria-expanded={open()}
        aria-controls="highlights-menu-panel"
        onClick={onTriggerClick}
        onKeyDown={onTriggerKeyDown}
      >
        Highlights
      </button>
      <Show when={open()}>
        <div class={styles.panel} id="highlights-menu-panel" role="dialog" aria-label="Highlights">
          <For each={HIGHLIGHT_ITEMS}>
            {(item, i) => (
              <a
                ref={(el) => (itemEls[i()] = el)}
                class={styles.item}
                classList={{ [styles.itemOn]: active() === i() }}
                href={`${props.base}#highlights-${item.card}`}
                tabIndex={active() === i() ? 0 : -1}
                data-highlight={item.card}
                onPointerEnter={() => setActive(i())}
                onFocus={() => setActive(i())}
                onClick={(event) => onItemClick(event, item)}
                onKeyDown={(event) => onItemKeyDown(event, i())}
              >
                <span class={styles.number}>{item.number}</span>{" "}
                <span class={styles.name}>{item.name}</span>
              </a>
            )}
          </For>
        </div>
      </Show>
    </div>
  );
}

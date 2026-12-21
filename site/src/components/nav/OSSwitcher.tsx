/**
 * OS switcher island (nav): segmented radio group bound to the shared platform store.
 * With `popover`, hovering or focusing an icon shows that version's card (download or
 * roadmap button) in the nav menu style; clicking still switches the hero laptop.
 */
import { For, Show, createSignal, onCleanup, onMount } from "solid-js";
import { initPlatform, platform, setPlatform } from "~/lib/os";
import { platformOrder, type PlatformId } from "~/data/platforms";
import { announceMenuOpen, onOtherMenuOpen, platformCard } from "./menu-state";
import styles from "./OSSwitcher.module.css";

const labels: Record<PlatformId, string> = { mac: "macOS", windows: "Windows", linux: "Linux" };

const OPEN_DELAY_MS = 120;
const CLOSE_DELAY_MS = 160;
/** Minimum gap between the popover and the viewport edge. */
const EDGE_GAP = 12;

export default function OSSwitcher(props: { popover?: boolean }) {
  const buttons: HTMLButtonElement[] = [];
  const [shown, setShown] = createSignal<PlatformId | null>(null);
  let root: HTMLDivElement | undefined;
  let openTimer: number | undefined;
  let closeTimer: number | undefined;

  const clearTimers = () => {
    window.clearTimeout(openTimer);
    window.clearTimeout(closeTimer);
    openTimer = closeTimer = undefined;
  };

  function show(id: PlatformId, immediate: boolean) {
    if (!props.popover) return;
    window.clearTimeout(closeTimer);
    closeTimer = undefined;
    const apply = () => {
      openTimer = undefined;
      if (shown() === null) announceMenuOpen("platform");
      setShown(id);
    };
    // Moving between icons while open switches instantly; the first open waits for hover intent.
    if (immediate || shown() !== null) {
      window.clearTimeout(openTimer);
      apply();
    } else if (openTimer === undefined) {
      openTimer = window.setTimeout(apply, OPEN_DELAY_MS);
    }
  }

  function hide(immediate: boolean) {
    window.clearTimeout(openTimer);
    openTimer = undefined;
    if (immediate) {
      window.clearTimeout(closeTimer);
      closeTimer = undefined;
      setShown(null);
      return;
    }
    if (closeTimer === undefined) closeTimer = window.setTimeout(() => {
      closeTimer = undefined;
      setShown(null);
    }, CLOSE_DELAY_MS);
  }

  onMount(() => {
    initPlatform();
    if (!props.popover) return;
    const offOther = onOtherMenuOpen("platform", () => hide(true));
    const onPointerDown = (event: PointerEvent) => {
      if (shown() !== null && root && !root.contains(event.target as Node)) hide(true);
    };
    document.addEventListener("pointerdown", onPointerDown, true);
    onCleanup(() => {
      offOther();
      document.removeEventListener("pointerdown", onPointerDown, true);
      clearTimers();
    });
  });

  function choose(id: PlatformId, moveFocus: boolean) {
    setPlatform(id);
    if (moveFocus) buttons[platformOrder.indexOf(id)]?.focus();
  }

  function onKeyDown(event: KeyboardEvent) {
    const current = platformOrder.indexOf(platform());
    let next: number | null = null;
    if (event.key === "ArrowRight" || event.key === "ArrowDown") next = (current + 1) % platformOrder.length;
    else if (event.key === "ArrowLeft" || event.key === "ArrowUp") next = (current - 1 + platformOrder.length) % platformOrder.length;
    else if (event.key === "Home") next = 0;
    else if (event.key === "End") next = platformOrder.length - 1;
    if (next === null) return;
    event.preventDefault();
    choose(platformOrder[next], true);
    show(platformOrder[next], true);
  }

  const card = () => {
    const id = shown();
    return id ? platformCard(id) : null;
  };

  /** Centred under the switcher, nudged left when the viewport edge would clip it. */
  function keepInViewport(panel: HTMLElement) {
    requestAnimationFrame(() => {
      const overflow = panel.getBoundingClientRect().right - (window.innerWidth - EDGE_GAP);
      if (overflow > 0) panel.style.setProperty("--panel-shift", `${-Math.ceil(overflow)}px`);
    });
  }

  return (
    <div
      class={styles.root}
      ref={root}
      onPointerLeave={(event) => {
        if (event.pointerType !== "touch") hide(false);
      }}
      onPointerEnter={() => {
        window.clearTimeout(closeTimer);
        closeTimer = undefined;
      }}
      onKeyDown={(event) => {
        if (event.key === "Escape" && shown() !== null) {
          event.preventDefault();
          hide(true);
          buttons[platformOrder.indexOf(platform())]?.focus();
        }
      }}
      onFocusOut={(event) => {
        const next = event.relatedTarget as Node | null;
        if (!next || !root?.contains(next)) hide(true);
      }}
    >
    <div class={styles.switcher} role="radiogroup" aria-label="Operating system" onKeyDown={onKeyDown}>
      <For each={platformOrder}>
        {(id, i) => (
          <button
            type="button"
            role="radio"
            aria-label={labels[id]}
            aria-checked={platform() === id}
            tabIndex={platform() === id ? 0 : -1}
            ref={(el) => (buttons[i()] = el)}
            class={styles.option}
            classList={{ [styles.on]: platform() === id }}
            aria-describedby={props.popover && shown() === id ? "platform-popover" : undefined}
            onClick={() => {
              choose(id, false);
              show(id, true);
            }}
            onPointerEnter={(event) => {
              if (event.pointerType !== "touch") show(id, false);
            }}
            onFocus={(event) => {
              if ((event.currentTarget as HTMLElement).matches(":focus-visible")) show(id, true);
            }}
          >
            {id === "mac" ? (
              <svg width="13" height="15" viewBox="0 0 24 24" aria-hidden="true">
                <path
                  fill="currentColor"
                  d="M12.152 6.896c-.948 0-2.415-1.078-3.96-1.04-2.04.027-3.91 1.183-4.961 3.014-2.117 3.675-.546 9.103 1.519 12.09 1.013 1.454 2.208 3.09 3.792 3.039 1.52-.065 2.09-.987 3.935-.987 1.831 0 2.35.987 3.96.948 1.637-.026 2.676-1.48 3.676-2.948 1.156-1.688 1.636-3.325 1.662-3.415-.039-.013-3.182-1.221-3.22-4.857-.026-3.04 2.48-4.494 2.597-4.559-1.429-2.09-3.623-2.324-4.39-2.376-2-.156-3.675 1.09-4.61 1.09zM15.53 3.83c.843-1.012 1.4-2.427 1.245-3.83-1.207.052-2.662.805-3.532 1.818-.78.896-1.454 2.338-1.273 3.714 1.338.104 2.715-.688 3.559-1.701"
                />
              </svg>
            ) : id === "windows" ? (
              <svg width="12" height="12" viewBox="0 0 24 24" aria-hidden="true">
                <path fill="currentColor" d="M0 0h11.2v11.2H0zM12.8 0H24v11.2H12.8zM0 12.8h11.2V24H0zM12.8 12.8H24V24H12.8z" />
              </svg>
            ) : (
              <svg width="13" height="15" viewBox="0 0 24 24" aria-hidden="true">
                <path
                  fill="currentColor"
                  fill-rule="evenodd"
                  d="M12 1c-2.7 0-4.3 2.1-4.3 5 0 1.5.3 2.5-.7 4.1C5.7 12.3 4.3 14.6 4.3 17c0 .9.2 1.7.5 2.3-1 .4-1.7 1-1.7 1.8C3.1 22.4 5 23 6.8 23c1.1 0 2-.3 2.6-.8.8.2 1.7.3 2.6.3s1.8-.1 2.6-.3c.6.5 1.5.8 2.6.8 1.8 0 3.7-.6 3.7-1.9 0-.8-.7-1.4-1.7-1.8.3-.6.5-1.4.5-2.3 0-2.4-1.4-4.7-2.7-6.9-1-1.6-.7-2.6-.7-4.1 0-2.9-1.6-5-4.3-5zm0 10.3c-2.1 0-3.6 2.2-3.6 5.1 0 2.2 1.5 3.6 3.6 3.6s3.6-1.4 3.6-3.6c0-2.9-1.5-5.1-3.6-5.1zM10.3 5.2a1 1.3 0 1 0 0 2.6 1 1.3 0 1 0 0-2.6zm3.4 0a1 1.3 0 1 0 0 2.6 1 1.3 0 1 0 0-2.6z"
                />
              </svg>
            )}
          </button>
        )}
      </For>
    </div>
      <Show when={card()}>
        {(c) => (
          <div class={styles.panel} ref={keepInViewport} id="platform-popover" role="dialog" aria-label={c().title}>
            <div class={styles.card}>
              <p class={styles.eyebrow}>{c().eyebrow}</p>
              <p class={styles.title}>{c().title}</p>
              <p class={styles.meta}>{c().meta}</p>
              <a class={styles.cta} href={c().href} onClick={() => hide(true)}>
                {c().download && (
                  <svg width="11" height="13" viewBox="0 0 24 24" aria-hidden="true">
                    <path
                      fill="currentColor"
                      d="M12.152 6.896c-.948 0-2.415-1.078-3.96-1.04-2.04.027-3.91 1.183-4.961 3.014-2.117 3.675-.546 9.103 1.519 12.09 1.013 1.454 2.208 3.09 3.792 3.039 1.52-.065 2.09-.987 3.935-.987 1.831 0 2.35.987 3.96.948 1.637-.026 2.676-1.48 3.676-2.948 1.156-1.688 1.636-3.325 1.662-3.415-.039-.013-3.182-1.221-3.22-4.857-.026-3.04 2.48-4.494 2.597-4.559-1.429-2.09-3.623-2.324-4.39-2.376-2-.156-3.675 1.09-4.61 1.09zM15.53 3.83c.843-1.012 1.4-2.427 1.245-3.83-1.207.052-2.662.805-3.532 1.818-.78.896-1.454 2.338-1.273 3.714 1.338.104 2.715-.688 3.559-1.701"
                    />
                  </svg>
                )}
                {c().cta}
              </a>
            </div>
          </div>
        )}
      </Show>
    </div>
  );
}

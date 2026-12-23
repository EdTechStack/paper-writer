/** Features menu (board a2U0M): hover/click trigger, five preview videos, keyboard list. */
import { For, Show, createEffect, createSignal, on, onCleanup, onMount } from "solid-js";
import { animate } from "motion";
import { requestTileSheet, scrollToSection } from "~/lib/page-events";
import {
  announceMenuOpen,
  DEFAULT_FEATURE_INDEX,
  FEATURE_ITEMS,
  featureIndex,
  menuKeyAction,
  onOtherMenuOpen,
  triggerKeyAction,
  type FeatureItem,
} from "./menu-state";
import { product } from "~/data/product";
import styles from "./FeaturesMenu.module.css";

const OPEN_DELAY_MS = 120;
const CLOSE_DELAY_MS = 160;
const SLIDE_MS = 220;

export default function FeaturesMenu(props: { technicalHref: string; base: string; landing: boolean }) {
  const [open, setOpen] = createSignal(false);
  const [pinned, setPinned] = createSignal(false);
  const [active, setActive] = createSignal(DEFAULT_FEATURE_INDEX);
  const [reduced, setReduced] = createSignal(false);

  let root: HTMLDivElement | undefined;
  let trigger: HTMLButtonElement | undefined;
  let track: HTMLDivElement | undefined;
  const itemEls: HTMLAnchorElement[] = [];
  const videoEls: Array<HTMLVideoElement | undefined> = [];
  let openTimer: number | undefined;
  let closeTimer: number | undefined;

  const mediaBase = () => {
    const base = props.base.endsWith("/") ? props.base : `${props.base}/`;
    return `${base}media/features/`;
  };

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
        setActive(DEFAULT_FEATURE_INDEX);
        setOpen(true);
        setPinned(false);
        announceMenuOpen("features");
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
    setActive(DEFAULT_FEATURE_INDEX);
    setPinned(true);
    if (!open()) {
      setOpen(true);
      announceMenuOpen("features");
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
      setActive(DEFAULT_FEATURE_INDEX);
      setPinned(true);
      setOpen(true);
      announceMenuOpen("features");
      focusActive();
    } else {
      close(true);
    }
  }

  function itemHref(item: FeatureItem) {
    return props.landing ? `${props.base}#features` : `${props.base}?sheet=${item.sheet}`;
  }

  function onItemClick(event: MouseEvent, item: FeatureItem) {
    if (!props.landing) {
      close(false);
      return;
    }
    if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey || event.button !== 0) return;
    event.preventDefault();
    close(false);
    scrollToSection("features");
    requestTileSheet(item.sheet);
  }

  function onItemKeyDown(event: KeyboardEvent, index: number) {
    const action = menuKeyAction(event.key, index);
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
    const mq = window.matchMedia?.("(prefers-reduced-motion: reduce)");
    const syncReduced = () => setReduced(mq?.matches ?? false);
    syncReduced();
    mq?.addEventListener?.("change", syncReduced);
    const params = new URLSearchParams(window.location.search);
    if (params.get("menu") === "open") {
      setActive(featureIndex(params.get("preview")));
      setOpen(true);
      announceMenuOpen("features");
    }
    const offOtherMenu = onOtherMenuOpen("features", () => close(false));
    document.addEventListener("pointerdown", onDocumentPointerDown, true);
    onCleanup(() => {
      offOtherMenu();
      document.removeEventListener("pointerdown", onDocumentPointerDown, true);
      mq?.removeEventListener?.("change", syncReduced);
    });
  });

  // Slide between previews: 220 ms, no fade.
  createEffect(
    on(
      active,
      (index) => {
        if (!track) return;
        const target = `translateX(${-index * 20}%)`;
        if (reduced()) {
          track.style.transform = target;
          return;
        }
        animate(track, { transform: target }, { duration: SLIDE_MS / 1000, ease: "easeOut" });
      },
      { defer: true },
    ),
  );

  // Play the active feature once from 0; other videos pause. Load all five on first open.
  createEffect(
    on(
      [open, active, reduced],
      ([isOpen, index, isReduced]) => {
        if (!isOpen) {
          for (const video of videoEls) video?.pause();
          videoEls.length = 0;
          return;
        }
        if (isReduced) return;
        const videos = videoEls.filter((video): video is HTMLVideoElement => Boolean(video));
        if (videos.length === 0) return;
        for (const video of videos) {
          video.preload = "auto";
          if (video.readyState === 0) video.load();
        }
        const current = videoEls[index];
        for (const video of videos) {
          if (video !== current) video.pause();
        }
        if (current) {
          try {
            current.pause();
            current.currentTime = 0;
          } catch {
            // Metadata not loaded yet; play() starts from the beginning.
          }
          void current.play().catch(() => {});
        }
      },
      { defer: true },
    ),
  );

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
        aria-controls="features-menu-panel"
        onClick={onTriggerClick}
        onKeyDown={onTriggerKeyDown}
      >
        Features
      </button>
      <Show when={open()}>
        <div class={styles.panel} id="features-menu-panel" role="dialog" aria-label="Features">
          <div class={styles.body}>
            <div class={styles.tabs} role="tablist" aria-orientation="vertical" aria-label="Feature previews">
              <For each={FEATURE_ITEMS}>
                {(item, i) => (
                  <a
                    role="tab"
                    id={`feature-tab-${item.id}`}
                    href={itemHref(item)}
                    aria-selected={active() === i()}
                    aria-controls={`feature-panel-${item.id}`}
                    tabIndex={active() === i() ? 0 : -1}
                    ref={(el) => (itemEls[i()] = el)}
                    class={styles.item}
                    classList={{ [styles.itemOn]: active() === i() }}
                    onPointerEnter={() => setActive(i())}
                    onFocus={() => setActive(i())}
                    onClick={(event) => onItemClick(event, item)}
                    onKeyDown={(event) => onItemKeyDown(event, i())}
                  >
                    <span class={styles.eyebrow}>{item.eyebrow}</span>
                    <span class={styles.title}>{item.title}</span>
                  </a>
                )}
              </For>
            </div>
            <div class={styles.preview}>
              <div
                class={styles.track}
                ref={(el) => {
                  track = el;
                  el.style.transform = `translateX(${-active() * 20}%)`;
                }}
              >
                <For each={FEATURE_ITEMS}>
                  {(item, i) => (
                    <div
                      class={styles.slide}
                      style={{ "background-color": item.stage }}
                      id={`feature-panel-${item.id}`}
                      role="tabpanel"
                      aria-labelledby={`feature-tab-${item.id}`}
                      aria-hidden={active() === i() ? undefined : "true"}
                    >
                      <Show
                        when={!reduced()}
                        fallback={
                          <img
                            class={styles.media}
                            src={`${mediaBase()}${item.id}-last.webp`}
                            alt=""
                            draggable={false}
                          />
                        }
                      >
                        <video
                          class={styles.media}
                          ref={(el) => {
                            videoEls[i()] = el;
                          }}
                          src={`${mediaBase()}${item.id}.mp4`}
                          poster={`${mediaBase()}${item.id}-first.webp`}
                          preload="none"
                          muted
                          playsinline
                          loop={false}
                          tabIndex={-1}
                          aria-hidden="true"
                        />
                      </Show>
                    </div>
                  )}
                </For>
              </div>
            </div>
          </div>
          <a
            class={styles.footer}
            href={props.technicalHref}
            onClick={() => close(false)}
          >
            <span class={styles.footerCopy}>
              <span class={styles.footerTitle}>Under the hood</span>
              <span class={styles.footerSub}>Typst and LaTeX, {product.downloadMb} MB, Zotero and Overleaf.</span>
            </span>
            <svg width="12" height="12" viewBox="0 0 14 14" aria-hidden="true">
              <path
                d="M1.5 7h11M8 2.5L12.5 7 8 11.5"
                fill="none"
                stroke="currentColor"
                stroke-width="1.4"
                stroke-linecap="round"
                stroke-linejoin="round"
              />
            </svg>
          </a>
        </div>
      </Show>
    </div>
  );
}

/**
 * Highlights carousel island (board a2TZG / a2X9T).
 * Track/cards come from Astro (static markup with <Picture>); this island owns
 * the slide spring, drag/swipe, pager, play/pause and autoplay rules.
 * Spring = the app's `spring.default` from ui/src/design/motion/core.ts.
 */
import { animate, type AnimationPlaybackControls } from "motion";
import { For, createEffect, createSignal, onCleanup, onMount, type JSX } from "solid-js";
import {
  consumePendingHighlight,
  onHighlightRequest,
  scrollToSection,
} from "~/lib/page-events";
import styles from "./HighlightsCarousel.module.css";
import {
  AUTOPLAY_MS,
  AUTOPLAY_VISIBLE_RATIO,
  carouselReducer,
  isAutoplaying,
  parseHighlightHash,
  type CarouselAction,
  type CarouselState,
} from "./carousel";

/** ui/src/design/motion/core.ts -> spring.default */
const SPRING = { type: "spring", bounce: 0, duration: 0.35 } as const;
const DOT_ACTIVE = 48;
const DOT_IDLE = 8;
/** Inactive dot keeps a 24 px touch target, with the 8 px bar centered inside. */
const DOT_HIT = 24;

interface Props {
  count: number;
  children?: JSX.Element;
}

export default function HighlightsCarousel(props: Props) {
  const [state, setState] = createSignal<CarouselState>({
    index: 0,
    count: props.count,
    playing: true,
    inView: false,
    hovered: false,
    focused: false,
    reducedMotion: false,
  });
  /** 0..1 elapsed progress of the active card's 5 s slot. */
  const [progress, setProgress] = createSignal(1);
  const [ready, setReady] = createSignal(false);

  let root: HTMLDivElement | undefined;
  let viewport: HTMLDivElement | undefined;
  let track: HTMLDivElement | undefined;
  let slide: AnimationPlaybackControls | undefined;
  let raf = 0;
  let lastFrame = 0;
  let progressMs = 0;
  const dots: HTMLButtonElement[] = [];

  const cards = () => (track ? Array.from(track.querySelectorAll<HTMLElement>("article")) : []);

  /** Centre the active card using the real laid-out card geometry (fractional width + gap from CSS). */
  const targetX = (index: number) => {
    const card = cards()[index];
    if (!card || !track || !viewport) return -index * 1220;
    const trackTransform = getComputedStyle(track).transform;
    const tx = trackTransform && trackTransform !== "none" ? new DOMMatrixReadOnly(trackTransform).m41 : 0;
    const cardRect = card.getBoundingClientRect();
    const viewRect = viewport.getBoundingClientRect();
    const cardCenterAtRest = cardRect.left + cardRect.width / 2 - tx;
    return viewRect.left + viewRect.width / 2 - cardCenterAtRest;
  };

  let slideSeq = 0;

  const slideTo = (index: number, velocity?: number) => {
    if (!track) return;
    slideSeq += 1;
    const x = targetX(index);
    slide?.stop();
    if (state().reducedMotion) {
      track.style.transform = `translateX(${x}px)`;
      return;
    }
    slide = animate(track, { x }, velocity !== undefined ? { ...SPRING, velocity } : SPRING);
  };

  const recenter = () => {
    if (!track) return;
    const seq = ++slideSeq;
    slide?.stop();
    slide = undefined;
    const apply = () => {
      if (track && seq === slideSeq) track.style.transform = `translateX(${targetX(state().index)}px)`;
    };
    apply();
    // Motion can write one last frame after stop(); keep the settled transform.
    requestAnimationFrame(apply);
  };

  const send = (action: CarouselAction, velocity?: number) => {
    const prev = state();
    const next = carouselReducer(prev, action);
    if (next === prev) return;
    setState(next);
    if (next.index !== prev.index) {
      progressMs = 0;
      setProgress(next.playing && !next.reducedMotion ? 0 : 1);
      // A wrap travels across the whole track; release velocity would fight it.
      const adjacent = Math.abs(next.index - prev.index) === 1;
      slideTo(next.index, adjacent ? velocity : undefined);
    }
  };

  const handleHighlightRequest = (card: number) => {
    const index = card - 1;
    if (!Number.isInteger(index) || index < 0 || index >= props.count) return;
    scrollToSection("highlights");
    send({ type: "play" });
    send({ type: "jump", index });
  };

  // Grow the active dot into the 48 px pill with the app spring (instant for reduced motion).
  let lastIndex = 0;
  createEffect(() => {
    const index = state().index;
    const prev = lastIndex;
    if (index === prev) return;
    lastIndex = index;
    for (const n of [prev, index]) {
      const el = dots[n];
      if (!el) continue;
      const trackEl = el.querySelector<HTMLElement>("[data-dot-track]");
      const fromOuter = n === prev ? DOT_ACTIVE : DOT_HIT;
      const toOuter = n === index ? DOT_ACTIVE : DOT_HIT;
      const fromInner = n === prev ? DOT_ACTIVE : DOT_IDLE;
      const toInner = n === index ? DOT_ACTIVE : DOT_IDLE;
      el.style.width = `${fromOuter}px`;
      if (trackEl) trackEl.style.width = `${fromInner}px`;
      if (state().reducedMotion) {
        el.style.width = `${toOuter}px`;
        if (trackEl) trackEl.style.width = `${toInner}px`;
      } else {
        animate(el, { width: toOuter }, SPRING);
        if (trackEl) animate(trackEl, { width: toInner }, SPRING);
      }
    }
  });

  const onKeyDown = (e: KeyboardEvent) => {
    if (e.defaultPrevented || e.altKey || e.ctrlKey || e.metaKey) return;
    const target = e.target as HTMLElement | null;
    if (target?.closest("input, textarea, select")) return;
    switch (e.key) {
      case "ArrowRight":
        e.preventDefault();
        send({ type: "next" });
        break;
      case "ArrowLeft":
        e.preventDefault();
        send({ type: "prev" });
        break;
      case "Home":
        e.preventDefault();
        send({ type: "jump", index: 0 });
        break;
      case "End":
        e.preventDefault();
        send({ type: "jump", index: props.count - 1 });
        break;
    }
  };

  const onFocusIn = (e: FocusEvent) => {
    const target = e.target as HTMLElement | null;
    // The play/pause button is the way back into autoplay: focusing it must not hold playback.
    if (target?.closest("[data-play]")) send({ type: "setFocused", value: false });
    else send({ type: "setFocused", value: true });
  };

  const onFocusOut = (e: FocusEvent) => {
    const next = e.relatedTarget as Node | null;
    if (next && root?.contains(next)) return;
    send({ type: "setFocused", value: false });
  };

  // Drag / swipe on the track.
  let dragging = false;
  let dragStartX = 0;
  let dragBaseX = 0;
  let dragVelocity = 0;
  let pressedCard = -1;
  let lastSample = { x: 0, t: 0 };

  const onPointerDown = (e: PointerEvent) => {
    if (e.pointerType === "mouse" && e.button !== 0) return;
    const target = e.target as HTMLElement | null;
    if (target?.closest("button, a")) return;
    // Stop text selection / native image drag from eating the gesture.
    if (e.pointerType === "mouse") e.preventDefault();
    const el = e.currentTarget as HTMLDivElement;
    const cardEl = target?.closest<HTMLElement>("article");
    pressedCard = cardEl ? cards().indexOf(cardEl) : -1;
    dragStartX = e.clientX;
    dragBaseX = targetX(state().index);
    dragVelocity = 0;
    lastSample = { x: e.clientX, t: performance.now() };
    dragging = true;
    slide?.stop();
    el.setPointerCapture(e.pointerId);
  };

  const onPointerMove = (e: PointerEvent) => {
    if (!dragging || !track) return;
    const dx = e.clientX - dragStartX;
    track.style.transform = `translateX(${dragBaseX + dx}px)`;
    const now = performance.now();
    const dt = now - lastSample.t;
    if (dt > 0) {
      const instant = ((e.clientX - lastSample.x) / dt) * 1000;
      dragVelocity = dragVelocity * 0.6 + instant * 0.4;
      lastSample = { x: e.clientX, t: now };
    }
  };

  const endDrag = (e: PointerEvent, cancelled: boolean) => {
    if (!dragging) return;
    dragging = false;
    const el = e.currentTarget as HTMLDivElement;
    if (el.hasPointerCapture(e.pointerId)) el.releasePointerCapture(e.pointerId);
    if (cancelled) {
      pressedCard = -1;
      slideTo(state().index, dragVelocity);
      return;
    }
    const dx = e.clientX - dragStartX;
    const v = dragVelocity;
    const threshold = 60;
    if (dx < -threshold || (v < -400 && dx < -8)) send({ type: "next" }, v);
    else if (dx > threshold || (v > 400 && dx > 8)) send({ type: "prev" }, v);
    else if (Math.abs(dx) < 6 && Math.abs(v) < 400 && pressedCard >= 0 && pressedCard !== state().index) {
      send({ type: "jump", index: pressedCard });
    } else slideTo(state().index, v);
    pressedCard = -1;
  };

  onMount(() => {
    recenter();
    const onResize = () => recenter();
    window.addEventListener("resize", onResize);
    // Card width can change without a window resize (e.g. height fit, fonts, zoom).
    // The first observer callback is the observe() notification; onMount already recentered.
    let roReady = false;
    const ro =
      typeof ResizeObserver !== "undefined"
        ? new ResizeObserver(() => {
            if (!roReady) {
              roReady = true;
              return;
            }
            recenter();
          })
        : undefined;
    if (ro && viewport) ro.observe(viewport);
    if (ro && track) ro.observe(track);
    // Reduced motion: autoplay starts off and slides jump.
    const mq = window.matchMedia("(prefers-reduced-motion: reduce)");
    const syncReduced = () => {
      const reduced = mq.matches;
      send({ type: "setReducedMotion", value: reduced });
      if (reduced) {
        progressMs = 0;
        setProgress(1);
        recenter();
      }
    };
    syncReduced();
    mq.addEventListener("change", syncReduced);

    // Deep link for snaps / testing: ?card=n opens card n paused (design resting state).
    const card = new URLSearchParams(window.location.search).get("card");
    if (card && /^\d+$/.test(card)) {
      const index = Number(card) - 1;
      if (index >= 0 && index < props.count) {
        setState((prev) => ({ ...prev, index, playing: false }));
        progressMs = 0;
        setProgress(1);
        recenter();
      }
    } else {
      // Cross-page link `#highlights-3`: start at card 3 with autoplay still on.
      const hashIndex = parseHighlightHash(window.location.hash, props.count);
      if (hashIndex !== null) {
        setState((prev) => ({ ...prev, index: hashIndex }));
        progressMs = 0;
        setProgress(state().reducedMotion ? 1 : 0);
        recenter();
      }
    }

    const offHighlightRequest = onHighlightRequest(handleHighlightRequest);
    const pendingHighlight = consumePendingHighlight();
    if (pendingHighlight !== null) handleHighlightRequest(pendingHighlight);

    // Same-page hash link `#highlights-3`: jump with autoplay still on.
    const onHashChange = () => {
      const index = parseHighlightHash(window.location.hash, props.count);
      if (index === null) return;
      send({ type: "play" });
      send({ type: "jump", index });
    };
    window.addEventListener("hashchange", onHashChange);

    // Autoplay starts once 40 % of the card viewport is visible and pauses below that.
    const observerTarget = viewport ?? root;
    let observer: IntersectionObserver | undefined;
    if (observerTarget && "IntersectionObserver" in window) {
      observer = new IntersectionObserver(
        (entries) => {
          const entry = entries[entries.length - 1];
          if (entry) {
            send({
              type: "setInView",
              value: entry.intersectionRatio >= AUTOPLAY_VISIBLE_RATIO,
            });
          }
        },
        { threshold: AUTOPLAY_VISIBLE_RATIO },
      );
      observer.observe(observerTarget);
    } else {
      send({ type: "setInView", value: true });
    }
    setReady(true);

    const tick = (now: number) => {
      if (isAutoplaying(state())) {
        if (!lastFrame) lastFrame = now;
        progressMs += now - lastFrame;
        lastFrame = now;
        if (progressMs >= AUTOPLAY_MS) {
          progressMs = 0;
          send({ type: "next" });
        } else {
          setProgress(progressMs / AUTOPLAY_MS);
        }
      } else {
        lastFrame = 0;
      }
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);

    onCleanup(() => {
      window.removeEventListener("resize", onResize);
      ro?.disconnect();
      observer?.disconnect();
      mq.removeEventListener("change", syncReduced);
      offHighlightRequest();
      window.removeEventListener("hashchange", onHashChange);
      cancelAnimationFrame(raf);
      slide?.stop();
    });
  });

  const playLabel = () => (state().playing && !state().reducedMotion ? "Pause highlights" : "Play highlights");

  return (
    <div
      ref={root}
      class={styles.carousel}
      role="region"
      aria-roledescription="carousel"
      aria-label="Paper Writer highlights"
      data-ready={ready() ? "true" : "false"}
      data-autoplaying={isAutoplaying(state()) ? "true" : "false"}
      onKeyDown={onKeyDown}
      onFocusIn={onFocusIn}
      onFocusOut={onFocusOut}
    >
      <div
        ref={viewport}
        class={styles.viewport}
        onPointerMove={(e) => {
          if (e.pointerType !== "touch" && !state().hovered) send({ type: "setHovered", value: true });
        }}
        onPointerLeave={() => send({ type: "setHovered", value: false })}
        onDragStart={(e) => e.preventDefault()}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={(e) => endDrag(e, false)}
        onPointerCancel={(e) => endDrag(e, true)}
      >
        <div ref={track} class={styles.track} style="transform: translateX(0px)">
          {props.children}
        </div>
      </div>

      <div class={styles.pager}>
        <div class={styles.dots} role="group" aria-label="Choose a highlight card">
          <For each={Array.from({ length: props.count }, (_, i) => i)}>
            {(i) => {
              const active = () => state().index === i;
              return (
                <button
                  ref={(el) => {
                    dots[i] = el;
                  }}
                  type="button"
                  class={styles.dot}
                  style={{ width: `${active() ? DOT_ACTIVE : DOT_HIT}px` }}
                  aria-label={`Show card ${i + 1} of ${props.count}`}
                  aria-current={active() ? "true" : undefined}
                  onClick={() => send({ type: "jump", index: i })}
                >
                  <span
                    class={styles.dotTrack}
                    data-dot-track
                    style={{ width: `${active() ? DOT_ACTIVE : DOT_IDLE}px` }}
                  >
                    <span
                      class={styles.dotFill}
                      style={{ width: `${active() ? progress() * 100 : 0}%` }}
                    />
                  </span>
                </button>
              );
            }}
          </For>
        </div>
        <button
          type="button"
          class={styles.play}
          data-play
          disabled={state().reducedMotion}
          aria-label={playLabel()}
          onClick={() => send({ type: "togglePlay" })}
        >
          {(() => {
            const playing = () => state().playing && !state().reducedMotion;
            return playing() ? (
              <svg width="16" height="18" viewBox="0 0 16 18" aria-hidden="true">
                <rect x="2.6" y="1.8" width="3.4" height="14.4" rx="1.2" fill="#1D1D1F" />
                <rect x="10" y="1.8" width="3.4" height="14.4" rx="1.2" fill="#1D1D1F" />
              </svg>
            ) : (
              <svg width="16" height="18" viewBox="0 0 16 18" aria-hidden="true">
                <path
                  d="M2 1.8v14.4c0 .8.9 1.3 1.6.9l11.6-7.2c.6-.4.6-1.4 0-1.8L3.6.9C2.9.5 2 1 2 1.8z"
                  fill="#1D1D1F"
                />
              </svg>
            );
          })()}
        </button>
      </div>

      <div class="sr-only" aria-live="polite" aria-atomic="true">
        Card {state().index + 1} of {props.count}
      </div>
    </div>
  );
}

/**
 * Motion system (overview §8). Springs for anything spatial, durations only for
 * pure opacity/color. Never invent other curves. Every helper is interruptible
 * (Motion animates from the current presentation value) and collapses to a
 * 150 ms opacity cross-fade when the user prefers reduced motion.
 *
 * All animations started here are tracked so `motionIdle()` can tell the
 * snapshot tooling (`useScreenReady`) when the screen has settled.
 */
import { animate as rawAnimate, type AnimationPlaybackControls, type DOMKeyframesDefinition } from "motion";
import { createSignal } from "solid-js";

export const spring = {
  default: { type: "spring", bounce: 0, duration: 0.35 },
  snappy: { type: "spring", bounce: 0, duration: 0.25 },
  sheet: { type: "spring", bounce: 0, duration: 0.42 },
  momentum: { type: "spring", bounce: 0.18, duration: 0.4 },
  /** Sidebar opening only: a little bounce (owner decision 2026-12-04). */
  sidebar: { type: "spring", bounce: 0.28, duration: 0.38 },
  /** Zoom by control, Select-mode lane: a small bounce (owner decisions 2026-12-04). */
  bouncy: { type: "spring", bounce: 0.2, duration: 0.35 },
} as const;

export const fade = {
  fast: { duration: 0.12, ease: "easeOut" },
  base: { duration: 0.2, ease: "easeOut" },
} as const;

export type SpringName = keyof typeof spring;
export type Keyframes = DOMKeyframesDefinition;
export type Transition = Parameters<typeof rawAnimate>[2];

// ── Reduced motion ───────────────────────────────────────────────────────────
const query = typeof window !== "undefined" ? window.matchMedia?.("(prefers-reduced-motion: reduce)") : undefined;
const [systemReduced, setSystemReduced] = createSignal(query?.matches ?? false);
query?.addEventListener?.("change", (e) => setSystemReduced(e.matches));
const [override, setOverride] = createSignal<boolean | null>(null);

/** Reactive: true when the system (or a dev override) asks for reduced motion. */
export const reducedMotion = () => override() ?? systemReduced();

/** Dev/test hook: force reduced motion on/off (`null` = follow the system). */
export function setReducedMotionOverride(value: boolean | null) {
  setOverride(value);
}

export const REDUCED = { duration: 0.15, ease: "easeOut" } as const;

// ── Tracking (for motionIdle) ────────────────────────────────────────────────
// An interrupted animation is stopped and its `finished` promise may never
// settle, so idleness is judged by polling each animation's `state`.
const running = new Set<AnimationPlaybackControls>();

function track(controls: AnimationPlaybackControls): AnimationPlaybackControls {
  running.add(controls);
  const done = () => running.delete(controls);
  controls.finished.then(done, done);
  return controls;
}

function busy(): boolean {
  for (const c of running) if (c.state !== "running") running.delete(c);
  return running.size > 0;
}

// ── Instant mode (deterministic snapshots) ───────────────────────────────────
// Deep links (`--screen`) render the final state of every animation at once:
// screenshots never catch a spring mid-flight, and capture works even when the
// display is asleep (WebKit pauses animation frames then).
let instant = false;

/** Make every animation jump to its end state (set at boot for `--screen` deep links). */
export function setInstantMotion(value: boolean) {
  instant = value;
}

/** True while every animation jumps to its end state (deep links, tests). */
export function instantMotion(): boolean {
  return instant;
}

// ── Dev hooks: slow motion + tap (Issue 5b) ─────────────────────────────────
let timeScale = 1;

/** Base values of the CSS fade tokens (matches `design/tokens.css`). */
const FADE_TOKENS = { "--fade-fast": 120, "--fade-base": 200 } as const;

function applyFadeTokens(scale: number) {
  if (typeof document === "undefined") return;
  const root = document.documentElement;
  for (const [name, ms] of Object.entries(FADE_TOKENS)) {
    if (scale === 1) root.style.removeProperty(name);
    else root.style.setProperty(name, `${ms * scale}ms ease-out`);
  }
}

/**
 * Dev only: multiply every spring/fade duration (Motion Lab / Perf HUD "slow
 * motion ×5"). Clamped to 1–10; ignored in release builds. Scale 1 restores the
 * `--fade-fast` / `--fade-base` token values (removes the inline override).
 */
export function setMotionTimeScale(n: number) {
  if (!import.meta.env.DEV) return;
  const value = Number.isFinite(n) ? n : 1;
  timeScale = Math.min(10, Math.max(1, value));
  applyFadeTokens(timeScale);
}

export function motionTimeScale(): number {
  return timeScale;
}

type Tap = (el: Element, to: Keyframes, transition: Transition) => void;
let tap: Tap | null = null;

/** Dev/test hook: observe every `animate()` call (`null` removes it). */
export function tapMotion(fn: Tap | null) {
  tap = fn;
}

/** Multiply the numeric durations/delays of a Motion transition (slow motion). */
function scaled(transition: Transition, scale: number): Transition {
  if (scale === 1 || !transition || typeof transition !== "object" || Array.isArray(transition)) return transition;
  const next: Record<string, unknown> = { ...transition };
  if (typeof next.duration === "number") next.duration *= scale;
  if (typeof next.delay === "number") next.delay *= scale;
  return next as Transition;
}

/** The only entry point to Motion's `animate` in the app (tracked). */
export function animate(el: Element, to: Keyframes, transition: Transition): AnimationPlaybackControls {
  const t = scaled(transition, timeScale);
  tap?.(el, to, t);
  if (instant) {
    // A plain zero-duration tween: spring transitions ignore `duration: 0`, so
    // they must not be spread in here (the sidebar pill then stayed put).
    void t;
    const c = rawAnimate(el, to, { duration: 0 });
    c.complete();
    writeNow(el, to);
    return c;
  }
  return track(rawAnimate(el, to, t));
}

/** Resolves once no tracked animation is running (immediately if none; gives up after `timeoutMs`). */
export function motionIdle(timeoutMs = 3000): Promise<void> {
  if (!busy()) return Promise.resolve();
  const start = performance.now();
  return new Promise((resolve) => {
    const check = () => (!busy() || performance.now() - start > timeoutMs ? resolve() : setTimeout(check, 16));
    setTimeout(check, 16);
  });
}

const TRANSFORM_KEYS = ["x", "y", "scale", "scaleX", "scaleY"] as const;
const px = (v: unknown) => (typeof v === "number" ? `${v}px` : String(v));
const last = (v: unknown) => (Array.isArray(v) ? v[v.length - 1] : v);

/**
 * Write `to` to the element now. Motion renders on its next frame, so a value
 * set with `animate(…, { duration: 0 })` was not on screen yet when the caller
 * changed layout in the same task (Citations select mode: the rows sat 32 px
 * left for a frame after the checkbox column unmounted, then jumped back).
 * Motion's own render on the next frame writes the same values.
 */
function writeNow(el: Element, to: Keyframes) {
  const style = (el as HTMLElement).style;
  if (!style) return;
  const values = to as Record<string, unknown>;
  const parts: string[] = [];
  let given = false;
  for (const key of TRANSFORM_KEYS) {
    const v = last(values[key]);
    if (v === undefined || v === null) continue;
    given = true;
    // Identity values add nothing (no transform at rest, like Motion's own render).
    if (key === "x" || key === "y" ? Number.parseFloat(String(v)) === 0 : Number(v) === 1) continue;
    if (key === "x") parts.push(`translateX(${px(v)})`);
    else if (key === "y") parts.push(`translateY(${px(v)})`);
    else parts.push(`${key}(${v})`);
  }
  if (given) style.transform = parts.join(" ");
  for (const [key, raw] of Object.entries(values)) {
    if ((TRANSFORM_KEYS as readonly string[]).includes(key)) continue;
    const v = last(raw);
    if (v === undefined || v === null) continue;
    if (key.startsWith("--")) style.setProperty(key, String(v));
    else if (key === "opacity") style.opacity = String(v);
    else (style as unknown as Record<string, string>)[key] = px(v);
  }
}

/** Jump to values without animating (first layout, measurements); on screen at once. */
export function setInstant(el: Element, to: Keyframes) {
  rawAnimate(el, to, { duration: 0 }).complete();
  writeNow(el, to);
}

// ── Core helpers ─────────────────────────────────────────────────────────────

/**
 * How `move()` treats keyframes under reduced motion: the spatial values are
 * applied instantly (no slide, no scale, no bounce) and only the opacity part
 * is animated as a plain fade (rule 10).
 */
export function reduceKeyframes(to: Keyframes, reduced: boolean): { instant: Keyframes; animated: Keyframes } {
  if (!reduced) return { instant: {}, animated: to };
  const { opacity, ...rest } = to as Record<string, unknown>;
  return { instant: rest as Keyframes, animated: (opacity !== undefined ? { opacity } : {}) as Keyframes };
}

/**
 * Animate an element with a named spring. With reduced motion, only opacity is
 * animated (if present) and spatial properties jump to their final value.
 * `velocity` (px/s) hands off a gesture's release velocity (rule 6).
 */
export function move(el: Element, to: Keyframes, name: SpringName = "default", velocity?: number): AnimationPlaybackControls {
  const { instant, animated } = reduceKeyframes(to, reducedMotion());
  if (reducedMotion()) {
    setInstant(el, instant);
    return animate(el, animated, REDUCED);
  }
  const t = velocity !== undefined ? { ...spring[name], velocity } : spring[name];
  return animate(el, to, t);
}

/** Opacity/color only. */
export function fadeTo(el: Element, to: Keyframes, kind: keyof typeof fade = "base"): AnimationPlaybackControls {
  return animate(el, to, fade[kind]);
}

/** Pointer-down press feedback: scale to 0.97 in 100 ms; release springs back. */
export function press(el: HTMLElement) {
  if (reducedMotion()) return () => {};
  animate(el, { scale: 0.97 }, { duration: 0.1, ease: "easeOut" });
  return () => animate(el, { scale: 1 }, spring.snappy);
}

/**
 * Wire `press()` to an element: feedback on pointer-down (rule 1), released on
 * up/cancel/leave. Returns a cleanup function (use with `onCleanup`).
 */
export function bindPress(el: HTMLElement, isDisabled: () => boolean = () => false): () => void {
  let release: (() => unknown) | null = null;
  const down = (e: PointerEvent) => {
    if (e.button !== 0 || isDisabled()) return;
    release = press(el);
  };
  const up = () => {
    release?.();
    release = null;
  };
  el.addEventListener("pointerdown", down);
  el.addEventListener("pointerup", up);
  el.addEventListener("pointercancel", up);
  el.addEventListener("pointerleave", up);
  return () => {
    el.removeEventListener("pointerdown", down);
    el.removeEventListener("pointerup", up);
    el.removeEventListener("pointercancel", up);
    el.removeEventListener("pointerleave", up);
  };
}

/** Popovers/menus originate from their trigger (rule 3). `origin` is in viewport px. */
export function enterPopover(el: HTMLElement, origin?: { x: number; y: number }) {
  if (origin) {
    const r = el.getBoundingClientRect();
    el.style.transformOrigin = `${origin.x - r.left}px ${origin.y - r.top}px`;
  }
  if (reducedMotion()) return animate(el, { opacity: [0, 1] }, REDUCED);
  return animate(el, { opacity: [0, 1], scale: [0.97, 1] }, spring.snappy);
}

export function exitPopover(el: HTMLElement) {
  if (reducedMotion()) return animate(el, { opacity: 0 }, REDUCED);
  return animate(el, { opacity: 0, scale: 0.97 }, spring.snappy);
}

/** Sheets & palette: scale .96→1 + y 8→0 + opacity; scrim fades over 200 ms (rule 4). */
export function enterSheet(sheet: HTMLElement, scrim?: HTMLElement) {
  if (scrim) animate(scrim, { opacity: [0, 1] }, fade.base);
  if (reducedMotion()) return animate(sheet, { opacity: [0, 1] }, REDUCED);
  return animate(sheet, { opacity: [0, 1], scale: [0.96, 1], y: [8, 0] }, spring.sheet);
}

export function exitSheet(sheet: HTMLElement, scrim?: HTMLElement) {
  if (scrim) animate(scrim, { opacity: 0 }, fade.base);
  if (reducedMotion()) return animate(sheet, { opacity: 0 }, REDUCED);
  return animate(sheet, { opacity: 0, scale: 0.96, y: 8 }, spring.sheet);
}

/** Toasts enter from bottom-right: y 12→0 + opacity (rule 11). */
export function enterToast(el: HTMLElement) {
  if (reducedMotion()) return animate(el, { opacity: [0, 1] }, REDUCED);
  return animate(el, { opacity: [0, 1], y: [12, 0] }, spring.default);
}

/** Exit along the entry path, or to the right after a swipe (with release velocity, px/s). */
export function exitToast(el: HTMLElement, swipe?: { x: number; velocity: number }) {
  if (reducedMotion()) return animate(el, { opacity: 0 }, REDUCED);
  if (swipe) return animate(el, { x: swipe.x, opacity: 0 }, { ...spring.momentum, velocity: swipe.velocity });
  return animate(el, { opacity: 0, y: 12 }, spring.default);
}

/** Onboarding steps: forward = from +40 px right, back reverses (rule 5). */
export function slideStep(incoming: HTMLElement, outgoing: HTMLElement | undefined, dir: 1 | -1) {
  if (reducedMotion()) {
    if (outgoing) animate(outgoing, { opacity: 0 }, REDUCED);
    return animate(incoming, { opacity: [0, 1] }, REDUCED);
  }
  if (outgoing) animate(outgoing, { x: -40 * dir, opacity: 0 }, spring.default);
  return animate(incoming, { x: [40 * dir, 0], opacity: [0, 1] }, spring.default);
}

// ── Gesture math (rule 6) ────────────────────────────────────────────────────

/** Apple-style rubber band: resistance past a limit. Returns the displayed overshoot. */
export function rubberband(overshoot: number, dimension: number, constant = 0.55): number {
  const sign = Math.sign(overshoot);
  const x = Math.abs(overshoot);
  return sign * (1 - 1 / ((x * constant) / dimension + 1)) * dimension;
}

/**
 * Distance a flick travels before coming to rest (Apple's scroll deceleration).
 * `velocity` in px/s; `decelerationRate` 0.998 = normal, 0.99 = fast.
 */
export function project(velocity: number, decelerationRate = 0.998): number {
  return ((velocity / 1000) * decelerationRate) / (1 - decelerationRate);
}

/** Pick the snap point nearest to where a flick would land. */
export function snapTarget(position: number, velocity: number, points: readonly number[], decelerationRate = 0.998): number {
  const landing = position + project(velocity, decelerationRate);
  let best = points[0] ?? position;
  for (const p of points) if (Math.abs(p - landing) < Math.abs(best - landing)) best = p;
  return best;
}

/** Velocity tracker over the last ~100 ms of pointer samples (px/s). */
export function createVelocityTracker(windowMs = 100) {
  let samples: Array<{ t: number; v: number }> = [];
  return {
    push(value: number, t = performance.now()) {
      samples.push({ t, v: value });
      samples = samples.filter((s) => t - s.t <= windowMs);
    },
    velocity(): number {
      if (samples.length < 2) return 0;
      const a = samples[0]!;
      const b = samples[samples.length - 1]!;
      const dt = b.t - a.t;
      return dt > 0 ? ((b.v - a.v) / dt) * 1000 : 0;
    },
    reset() {
      samples = [];
    },
  };
}

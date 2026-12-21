/** Pure scroll-zoom math for the hero laptop stage. */
import type { ScreenRect } from "./screens";

export type Viewport = { width: number; height: number };
export type Rect = { x: number; y: number; width: number; height: number };
/**
 * `laptop`: the natural, untransformed laptop box in root-local px. `bottomInset`: the strip at the
 * bottom of the viewport the sticky download bar covers (its height + bottom gap); the settled
 * laptop stays above it.
 */
export type SceneLayout = { viewport: Viewport; laptop: Rect; bottomInset: number };
export type ElementTransform = { scale: number; tx: number; ty: number };
export type HeroFrame = {
  progress: number;
  phase: "a" | "b";
  laptop: ElementTransform;
  copy: { y: number; opacity: number };
};

/** Hero layout constants from hero.jsx and the review round. */
export const HERO_LAYOUT = {
  paddingTop: 72,
  copyHeight: 204,
  stageWidth: 1200,
  stageHeight: 724,
  laptopTop: -150,
  laptopWidth: 1200,
  laptopHeight: 967,
  navHeight: 44,
  /** Phase A (copy leaves, stage settles) ends here; phase B (zoom to screen) follows. */
  phaseAEnd: 0.24,
  /** Space kept below the nav and above the settled laptop box. */
  fitMargin: 8,
  /** Upward travel of the hero copy while it fades out. */
  copyTravel: 140,
  /** Visible laptop inside its image box (fractions of the box height; all three laptop photos). */
  contentTop: 0.18,
  contentBottom: 0.83,
} as const;

export function clamp01(n: number): number {
  return n < 0 ? 0 : n > 1 ? 1 : n;
}

function smoothstep(t: number): number {
  const e = clamp01(t);
  return e * e * (3 - 2 * e);
}

/** Map page scrollY to pinned-hero progress 0..1. */
export function progressFromScroll(scrollY: number, pinStart: number, distance: number): number {
  if (!(distance > 0)) return scrollY >= pinStart ? 1 : 0;
  return clamp01((scrollY - pinStart) / distance);
}

function clean(n: number): number {
  return Math.abs(n) < 1e-9 ? 0 : n;
}

function lerp(from: number, to: number, t: number): number {
  return from + (to - from) * t;
}

function lerpTransform(from: ElementTransform, to: ElementTransform, t: number): ElementTransform {
  return {
    scale: lerp(from.scale, to.scale, t),
    tx: clean(lerp(from.tx, to.tx, t)),
    ty: clean(lerp(from.ty, to.ty, t)),
  };
}

/**
 * Rest scale and phase-A end state. The scene only ever moves forward
 * (owner review 2026-12-17: never shrink while scrolling). Short viewports get
 * a slightly smaller laptop from scroll 0, so after phase A the whole visible
 * laptop fits between the nav and the sticky download bar at that same scale;
 * phase A then only slides the scene up. Transforms are in root-local
 * (viewport) px, scaled around the laptop box's top-left corner.
 */
export function restScene(layout: SceneLayout): { rest: ElementTransform; settled: ElementTransform } {
  const { viewport, laptop, bottomInset } = layout;
  const m = HERO_LAYOUT.fitMargin;
  const topLimit = HERO_LAYOUT.navHeight + m;
  const bottomLimit = viewport.height - bottomInset - m;
  // Visible content relative to the laptop box top, at scale 1.
  const contentTop = laptop.height * HERO_LAYOUT.contentTop;
  const contentBottom = laptop.height * HERO_LAYOUT.contentBottom;
  const scale = Math.min(1, Math.max(0.1, (bottomLimit - topLimit) / (contentBottom - contentTop)));
  const tx = clean((viewport.width - laptop.width * scale) / 2 - laptop.x);

  const overflow = laptop.y + scale * contentBottom - bottomLimit;
  const maxLift = Math.max(0, laptop.y + scale * contentTop - topLimit);
  const lift = Math.min(Math.max(0, overflow), maxLift);
  return { rest: { scale, tx, ty: 0 }, settled: { scale, tx, ty: clean(-lift) } };
}

/** Phase-A end state (see `restScene`). */
export function settleScene(layout: SceneLayout): ElementTransform {
  return restScene(layout).settled;
}

/**
 * End-of-zoom transform: the active screen width equals the viewport width
 * (bezels just outside left/right), vertically centred below the nav.
 */
export function zoomedScene(layout: SceneLayout, screen: ScreenRect): ElementTransform {
  const { viewport, laptop } = layout;
  const base = laptop.width / HERO_LAYOUT.laptopWidth;
  const scale = viewport.width / (screen.width * base);
  const centerY = HERO_LAYOUT.navHeight + (viewport.height - HERO_LAYOUT.navHeight) / 2;
  const screenTop = centerY - (screen.height * base * scale) / 2;
  const tx = -laptop.x - scale * screen.left * base;
  const ty = screenTop - laptop.y - scale * screen.top * base;
  return { scale: clean(scale), tx: clean(tx), ty: clean(ty) };
}

/** Frame of the pinned hero for a scroll progress 0..1. */
export function heroFrame(
  progress: number,
  layout: SceneLayout,
  screen: ScreenRect,
): HeroFrame {
  const p = clamp01(progress);
  const { rest, settled } = restScene(layout);

  if (p <= HERO_LAYOUT.phaseAEnd) {
    const e = smoothstep(p / HERO_LAYOUT.phaseAEnd);
    return {
      progress: p,
      phase: "a",
      laptop: lerpTransform(rest, settled, e),
      copy: {
        y: clean(-HERO_LAYOUT.copyTravel * e),
        opacity: clean(1 - e),
      },
    };
  }

  const q = (p - HERO_LAYOUT.phaseAEnd) / (1 - HERO_LAYOUT.phaseAEnd);
  const e = smoothstep(q);
  return {
    progress: p,
    phase: "b",
    laptop: lerpTransform(settled, zoomedScene(layout, screen), e),
    copy: {
      y: -HERO_LAYOUT.copyTravel,
      opacity: 0,
    },
  };
}

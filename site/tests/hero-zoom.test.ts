import { describe, expect, it } from "vitest";
import {
  HERO_LAYOUT,
  heroFrame,
  progressFromScroll,
  settleScene,
  zoomedScene,
  type SceneLayout,
} from "~/components/hero/zoom";
import { screenRects } from "~/components/hero/screens";

const screen = screenRects.mac;
/** Sticky download bar: 60 px tall, 24 px above the viewport bottom. */
const BOTTOM_INSET = 84;

function layoutFor(width: number, height: number): SceneLayout {
  const laptopX = (width - 1200) / 2;
  const stageTop = HERO_LAYOUT.paddingTop + HERO_LAYOUT.copyHeight;
  return {
    viewport: { width, height },
    laptop: { x: laptopX, y: stageTop - 150, width: 1200, height: 967 },
    bottomInset: BOTTOM_INSET,
  };
}

describe("hero scroll progress", () => {
  it("maps scrollY to 0..1 clamped", () => {
    expect(progressFromScroll(44, 44, 800)).toBe(0);
    expect(progressFromScroll(444, 44, 800)).toBe(0.5);
    expect(progressFromScroll(844, 44, 800)).toBe(1);
    expect(progressFromScroll(-100, 44, 800)).toBe(0);
    expect(progressFromScroll(9999, 44, 800)).toBe(1);
  });

  it("degenerate distance never divides by zero", () => {
    expect(progressFromScroll(10, 44, 0)).toBe(0);
    expect(progressFromScroll(50, 44, 0)).toBe(1);
  });
});

describe("heroFrame phases", () => {
  const layout = layoutFor(1440, 900);

  it("starts with the natural stage and visible copy", () => {
    const f = heroFrame(0, layout, screen);
    expect(f.phase).toBe("a");
    expect(f.laptop).toEqual({ scale: 1, tx: 0, ty: 0 });
    expect(f.copy).toEqual({ y: 0, opacity: 1 });
  });

  it("phase A fades and moves the copy away", () => {
    const mid = heroFrame(HERO_LAYOUT.phaseAEnd / 2, layout, screen);
    expect(mid.copy.opacity).toBeLessThan(1);
    expect(mid.copy.opacity).toBeGreaterThan(0);
    expect(mid.copy.y).toBeLessThan(0);
    expect(mid.copy.y).toBeGreaterThan(-HERO_LAYOUT.copyTravel);
    // Phase A only slides; the scale it starts with is the scale it ends with (owner: forward only).
    expect(mid.laptop.scale).toBe(heroFrame(0, layout, screen).laptop.scale);
    expect(settleScene(layout).scale).toBe(mid.laptop.scale);
  });

  it.each([
    [1280, 720],
    [1440, 900],
    [1512, 982],
  ])("settles the whole laptop between the nav and the sticky bar at %ix%i", (width, height) => {
    const l = layoutFor(width, height);
    const f = heroFrame(HERO_LAYOUT.phaseAEnd, l, screen);
    expect(f.copy.opacity).toBe(0);
    const laptop = f.laptop;
    const top = l.laptop.y + laptop.ty + l.laptop.height * laptop.scale * HERO_LAYOUT.contentTop;
    const bottom = l.laptop.y + laptop.ty + l.laptop.height * laptop.scale * HERO_LAYOUT.contentBottom;
    // Root-local px = viewport px; the visible laptop sits between the nav and the bar's top edge.
    expect(laptop.scale).toBeLessThanOrEqual(1);
    expect(top).toBeGreaterThanOrEqual(HERO_LAYOUT.navHeight - 0.001);
    expect(bottom).toBeLessThanOrEqual(height - BOTTOM_INSET + 0.001);
  });

  it.each([
    [1280, 720],
    [1440, 900],
    [1512, 982],
    [1440, 1200],
  ])("laptop scale never decreases while scrolling at %ix%i", (width, height) => {
    const l = layoutFor(width, height);
    let last = 0;
    for (let i = 0; i <= 200; i++) {
      const s = heroFrame(i / 200, l, screen).laptop.scale;
      expect(s).toBeGreaterThanOrEqual(last - 1e-9);
      last = s;
    }
  });

  it("phase A leaves the stage alone when it already fits at scroll 0", () => {
    const tall = layoutFor(1440, 1200);
    const f = heroFrame(HERO_LAYOUT.phaseAEnd, tall, screen);
    expect(f.laptop).toEqual({ scale: 1, tx: 0, ty: 0 });
    expect(f.copy.opacity).toBe(0);
  });

  it.each([
    [1280, 720],
    [1440, 900],
    [1512, 982],
  ])("end of zoom fits screen width exactly at %ix%i, centred below nav", (width, height) => {
    const l = layoutFor(width, height);
    for (const rect of Object.values(screenRects)) {
      const f = heroFrame(1, l, rect);
      const base = l.laptop.width / HERO_LAYOUT.laptopWidth;
      const left = l.laptop.x + f.laptop.tx + f.laptop.scale * rect.left * base;
      const right = left + f.laptop.scale * rect.width * base;
      const top = l.laptop.y + f.laptop.ty + f.laptop.scale * rect.top * base;
      const bottom = top + f.laptop.scale * rect.height * base;
      expect(left).toBeCloseTo(0, 6);
      expect(right).toBeCloseTo(width, 6);
      expect((top + bottom) / 2).toBeCloseTo(HERO_LAYOUT.navHeight + (height - HERO_LAYOUT.navHeight) / 2, 6);
      expect(f.laptop.scale).toBeCloseTo(width / (rect.width * base), 6);
    }
  });

  it("zooms monotonically from the settled frame to the end", () => {
    const l = layoutFor(1440, 900);
    const settled = heroFrame(HERO_LAYOUT.phaseAEnd, l, screen);
    const end = heroFrame(1, l, screen);
    let prevScale = settled.laptop.scale;
    for (const p of [0.35, 0.5, 0.62, 0.75, 0.9]) {
      const f = heroFrame(p, l, screen);
      expect(f.phase).toBe("b");
      expect(f.laptop.scale).toBeGreaterThan(prevScale);
      expect(f.copy.opacity).toBe(0);
      prevScale = f.laptop.scale;
    }
    expect(end.laptop.scale).toBeGreaterThan(prevScale);
  });

  it("clamps out-of-range progress", () => {
    expect(heroFrame(-1, layout, screen)).toEqual(heroFrame(0, layout, screen));
    expect(heroFrame(2, layout, screen)).toEqual(heroFrame(1, layout, screen));
  });

  it("uses the active laptop's own screen rect", () => {
    const win = zoomedScene(layout, screenRects.windows);
    const linux = zoomedScene(layout, screenRects.linux);
    const mac = zoomedScene(layout, screen);
    expect(win.scale).not.toBeCloseTo(linux.scale, 6);
    expect(mac.scale).toBeCloseTo(layout.viewport.width / screen.width, 6);
  });
});

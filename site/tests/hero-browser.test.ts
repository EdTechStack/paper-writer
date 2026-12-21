import { createServer, type Server } from "node:http";
import { existsSync, readFileSync, statSync } from "node:fs";
import { extname, join } from "node:path";
import { fileURLToPath } from "node:url";
import type { AddressInfo } from "node:net";
import { chromium, type Browser, type Page } from "@playwright/test";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import { HERO_LAYOUT } from "~/components/hero/zoom";

const siteRoot = fileURLToPath(new URL("..", import.meta.url));
const dist = join(siteRoot, "dist");
const hasDist = existsSync(join(dist, "index.html"));

const MIME: Record<string, string> = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".json": "application/json",
  ".svg": "image/svg+xml",
  ".webp": "image/webp",
  ".avif": "image/avif",
  ".png": "image/png",
  ".woff2": "font/woff2",
  ".xml": "application/xml",
  ".txt": "text/plain",
  ".mp4": "video/mp4",
};

const SIZES = [
  [1280, 720],
  [1440, 900],
  [1512, 982],
] as const;

/** Sticky download bar's gap to the viewport bottom (Hero.module.css `--hero-bar-gap`). */
const BAR_GAP = 24;

let server: Server | undefined;
let browser: Browser;
let baseUrl = "";

async function openHero(width: number, height: number): Promise<{ page: Page; close: () => Promise<void> }> {
  const context = await browser.newContext({ viewport: { width, height } });
  const page = await context.newPage();
  await page.goto(baseUrl, { waitUntil: "networkidle" });
  await page.evaluate(() => document.fonts.ready);
  await page.waitForSelector("[data-hero-ready='true']");
  await nextFrames(page);
  return { page, close: () => context.close() };
}

async function nextFrames(page: Page) {
  await page.evaluate(
    () => new Promise<void>((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => resolve()))),
  );
}

async function scrollToProgress(page: Page, progress: number) {
  await page.evaluate((p) => {
    document.documentElement.style.scrollBehavior = "auto";
    const wrap = document.querySelector<HTMLElement>("[data-hero-scroll]")!;
    const hero = document.querySelector<HTMLElement>("[data-section='hero']")!;
    const pinStart = wrap.getBoundingClientRect().top + window.scrollY;
    const distance = Math.max(1, wrap.offsetHeight - hero.offsetHeight);
    window.scrollTo(0, pinStart + p * distance);
  }, progress);
  await nextFrames(page);
}

describe.skipIf(!hasDist)("hero browser checks (built site)", () => {
  beforeAll(async () => {
    server = createServer((req, res) => {
      const url = new URL(req.url ?? "/", "http://127.0.0.1");
      let rel = decodeURIComponent(url.pathname);
      if (rel.startsWith("/paper-writer/")) rel = rel.slice("/paper-writer/".length);
      else if (rel === "/paper-writer") rel = "";
      let file = join(dist, rel);
      if (!file.startsWith(dist)) {
        res.writeHead(403).end();
        return;
      }
      try {
        if (statSync(file).isDirectory()) file = join(file, "index.html");
        const body = readFileSync(file);
        res.writeHead(200, { "content-type": MIME[extname(file)] ?? "application/octet-stream" });
        res.end(body);
      } catch {
        res.writeHead(404).end("not found");
      }
    });
    await new Promise<void>((resolve) => server!.listen(0, "127.0.0.1", resolve));
    const { port } = server.address() as AddressInfo;
    baseUrl = `http://127.0.0.1:${port}/paper-writer/`;
    browser = await chromium.launch();
  });

  afterAll(async () => {
    await browser?.close();
    if (server) await new Promise<void>((resolve) => server!.close(() => resolve()));
  });

  it.each(SIZES)("at %ix%i phase A settles the whole laptop above the sticky bar", async (width, height) => {
    const { page, close } = await openHero(width, height);
    try {
      await scrollToProgress(page, HERO_LAYOUT.phaseAEnd);
      const state = await page.evaluate(() => {
        const lap = document.querySelector("[data-hero-laptop]")!.getBoundingClientRect();
        const bar = document.querySelector("[data-hero-bar]")!.getBoundingClientRect();
        const copy = getComputedStyle(document.querySelector("[data-hero-copy]")!);
        return {
          lapBottom: lap.bottom,
          lapTop: lap.top,
          barBottom: bar.bottom,
          barTop: bar.top,
          navBottom: document.querySelector('[data-section="nav"]')!.getBoundingClientRect().bottom,
          copyOpacity: Number(copy.opacity),
          viewportHeight: window.innerHeight,
        };
      });
      // The photo box has empty space above and below the laptop; check what is visible.
      const lapHeight = state.lapBottom - state.lapTop;
      const visibleTop = state.lapTop + lapHeight * HERO_LAYOUT.contentTop;
      const visibleBottom = state.lapTop + lapHeight * HERO_LAYOUT.contentBottom;
      expect(visibleTop).toBeGreaterThanOrEqual(state.navBottom - 0.5);
      expect(visibleBottom).toBeLessThanOrEqual(state.barTop + 0.5);
      expect(state.barBottom).toBeCloseTo(state.viewportHeight - BAR_GAP, 0);
      expect(state.copyOpacity).toBeLessThan(0.01);
    } finally {
      await close();
    }
  });

  it.each(SIZES)("at %ix%i end of zoom fills viewport width with the screen", async (width, height) => {
    const { page, close } = await openHero(width, height);
    try {
      await scrollToProgress(page, 1);
      const state = await page.evaluate(() => {
        const screen = document.querySelector("[data-hero-screen]")!.getBoundingClientRect();
        const lap = document.querySelector("[data-hero-laptop]")!.getBoundingClientRect();
        const bar = document.querySelector("[data-hero-bar]")!;
        const barRect = bar.getBoundingClientRect();
        return {
          screenLeft: screen.left,
          screenRight: screen.right,
          screenCenterY: (screen.top + screen.bottom) / 2,
          lapLeft: lap.left,
          lapWidth: lap.width,
          lapRight: lap.right,
          barBottom: barRect.bottom,
          barOpacity: Number(getComputedStyle(bar).opacity),
          navBottom: document.querySelector('[data-section="nav"]')!.getBoundingClientRect().bottom,
          innerWidth: window.innerWidth,
          innerHeight: window.innerHeight,
        };
      });
      expect(Math.abs(state.screenLeft)).toBeLessThanOrEqual(2);
      expect(Math.abs(state.screenRight - state.innerWidth)).toBeLessThanOrEqual(2);
      const centerTarget = state.navBottom + (state.innerHeight - state.navBottom) / 2;
      expect(Math.abs(state.screenCenterY - centerTarget)).toBeLessThanOrEqual(2);
      // Laptop body bounds (image itself has horizontal padding) stay outside the viewport.
      const bodyLeft = state.lapLeft + state.lapWidth * (100 / 1200);
      const bodyRight = state.lapLeft + state.lapWidth * (1100 / 1200);
      expect(bodyLeft).toBeLessThan(0);
      expect(bodyRight).toBeGreaterThan(state.innerWidth);
      // Download bar is still at the viewport bottom, no fade.
      expect(state.barBottom).toBeCloseTo(state.innerHeight - BAR_GAP, 0);
      expect(state.barOpacity).toBe(1);
    } finally {
      await close();
    }
  });

  it.each(SIZES)(
    "at %ix%i the download bar rides the viewport bottom, then parks above the templates strip",
    async (width, height) => {
      const { page, close } = await openHero(width, height);
      const read = () =>
        page.evaluate(() => {
          const bar = document.querySelector("[data-hero-bar]")!.getBoundingClientRect();
          const strip = document.querySelector("[data-hero-scroll]")!.nextElementSibling!.getBoundingClientRect();
          return { barTop: bar.top, barBottom: bar.bottom, stripTop: strip.top, innerHeight: window.innerHeight };
        });
      try {
        // Visible at the bottom from the first frame and through the whole zoom.
        for (const p of [0, 0.5, 1]) {
          await scrollToProgress(page, p);
          const s = await read();
          expect(s.barBottom).toBeCloseTo(s.innerHeight - BAR_GAP, 0);
        }
        // Past the pin it stops BAR_GAP above the templates strip and scrolls with it.
        await page.evaluate(() => {
          const wrap = document.querySelector<HTMLElement>("[data-hero-scroll]")!;
          window.scrollTo(0, wrap.getBoundingClientRect().bottom + window.scrollY - window.innerHeight / 2);
        });
        await nextFrames(page);
        const parked = await read();
        expect(parked.stripTop - parked.barBottom).toBeCloseTo(BAR_GAP, 0);
        expect(parked.barBottom).toBeLessThan(parked.innerHeight - BAR_GAP);
      } finally {
        await close();
      }
    },
  );

  it("OS switch swaps the laptop instantly; the video fills each screen, menu bar on the Mac only", async () => {
    const { page, close } = await openHero(1440, 900);
    try {
      const visibleScreen = () =>
        page.evaluate(() => {
          const root = document.querySelector<HTMLElement>("[data-section='hero']")!;
          const screen = root.querySelector<HTMLElement>("[data-hero-screen]")!;
          const sr = screen.getBoundingClientRect();
          const vr = screen.querySelector("video")!.getBoundingClientRect();
          const bar = screen.querySelector<HTMLElement>("[data-hero-menubar]")!;
          const laptops = [...root.querySelectorAll<HTMLElement>("[data-laptop]")];
          return {
            os: root.dataset.os,
            laptop: laptops.find((el) => getComputedStyle(el).visibility === "visible")?.dataset.laptop,
            screenChildren: [...screen.children].map((el) => el.tagName),
            menubar: getComputedStyle(bar).display !== "none",
            // Video spans the screen width and ends at its bottom; on the Mac it starts below the bar.
            videoFills: Math.abs(vr.bottom - sr.bottom) < 0.5 && Math.abs(vr.width - sr.width) < 0.5,
            videoTop: (vr.top - sr.top) / sr.height,
            animations: root.getAnimations({ subtree: true }).length,
            transition: getComputedStyle(laptops[0]!).transitionDuration,
          };
        });

      await page.locator('[data-section="nav"] button[role="radio"][aria-label="Windows"]').click();
      let state = await visibleScreen();
      expect(state.os).toBe("windows");
      expect(state.laptop).toBe("windows");
      expect(state.screenChildren).toEqual(["VIDEO", "IMG"]);
      expect(state.menubar).toBe(false);
      expect(state.videoTop).toBeCloseTo(0, 2);
      expect(state.videoFills).toBe(true);
      expect(state.animations).toBe(0);
      expect(state.transition).toBe("0s");

      await page.locator('[data-section="nav"] button[role="radio"][aria-label="Linux"]').click();
      state = await visibleScreen();
      expect(state.laptop).toBe("linux");
      expect(state.screenChildren).toEqual(["VIDEO", "IMG"]);
      expect(state.menubar).toBe(false);
      expect(state.videoTop).toBeCloseTo(0, 2);
      expect(state.videoFills).toBe(true);
      expect(state.animations).toBe(0);

      await page.locator('[data-section="nav"] button[role="radio"][aria-label="macOS"]').click();
      state = await visibleScreen();
      expect(state.laptop).toBe("mac");
      expect(state.screenChildren).toEqual(["VIDEO", "IMG"]);
      expect(state.menubar).toBe(true);
      expect(state.videoTop).toBeCloseTo(0.028, 2);
      expect(state.videoFills).toBe(true);
      expect(state.animations).toBe(0);
    } finally {
      await close();
    }
  });

  it("screen video waits for the scroll, then plays on every laptop", async () => {
    const { page, close } = await openHero(1440, 900);
    try {
      const video = () =>
        page.evaluate(() => {
          const v = document.querySelector<HTMLVideoElement>("[data-hero-video]")!;
          // Playwright's Chromium has no H.264, so "requested" (preload switched on) is the
          // portable signal; real browsers also report paused === false.
          return { preload: v.preload, paused: v.paused, loop: v.loop, muted: v.muted };
        });
      let state = await video();
      expect(state).toMatchObject({ preload: "none", paused: true, loop: true, muted: true });

      await scrollToProgress(page, 0.04);
      expect((await video()).preload).toBe("none");

      await scrollToProgress(page, 0.12);
      state = await video();
      expect(state.preload).toBe("auto");

      for (const os of ["Windows", "Linux"]) {
        await page.locator(`[data-section="nav"] button[role="radio"][aria-label="${os}"]`).click();
        const shown = await page.evaluate(() => {
          const v = document.querySelector<HTMLVideoElement>("[data-hero-video]")!;
          const r = v.getBoundingClientRect();
          return { display: getComputedStyle(v).display, width: r.width, preload: v.preload };
        });
        expect(shown.display).toBe("block");
        expect(shown.width).toBeGreaterThan(0);
        expect(shown.preload).toBe("auto");
      }
    } finally {
      await close();
    }
  });

  it("reduced motion keeps the hero static and unscaled", async () => {
    const context = await browser.newContext({ viewport: { width: 1440, height: 900 }, reducedMotion: "reduce" });
    const page = await context.newPage();
    try {
      await page.goto(baseUrl, { waitUntil: "networkidle" });
      await page.evaluate(() => document.fonts.ready);
      await page.waitForSelector("[data-hero-ready='true']");
      await page.evaluate(() => {
        document.documentElement.style.scrollBehavior = "auto";
        window.scrollTo(0, 500);
      });
      await nextFrames(page);
      const state = await page.evaluate(() => {
        const wrap = document.querySelector<HTMLElement>("[data-hero-scroll]")!;
        const hero = document.querySelector<HTMLElement>("[data-section='hero']")!;
        const lap = document.querySelector<HTMLElement>("[data-hero-laptop]")!;
        const bar = document.querySelector<HTMLElement>("[data-hero-bar]")!;
        const copy = document.querySelector<HTMLElement>("[data-hero-copy]")!;
        return {
          wrapHeight: wrap.offsetHeight,
          heroHeight: hero.offsetHeight,
          barSpace: bar.offsetHeight + parseFloat(getComputedStyle(bar).marginBottom),
          lapTransform: getComputedStyle(lap).transform,
          barTransform: getComputedStyle(bar).transform,
          copyOpacity: getComputedStyle(copy).opacity,
        };
      });
      // No pin distance: the wrapper is just the hero plus the bar parked below it.
      expect(state.wrapHeight).toBe(state.heroHeight + state.barSpace);
      expect(state.lapTransform).toBe("none");
      expect(state.barTransform).toBe("none");
      expect(state.copyOpacity).toBe("1");
      const video = await page.evaluate(() => {
        const v = document.querySelector<HTMLVideoElement>("[data-hero-video]")!;
        return { preload: v.preload, paused: v.paused };
      });
      expect(video).toEqual({ preload: "none", paused: true });
    } finally {
      await context.close();
    }
  });

  it("skips the zoom below 735 px", async () => {
    const { page, close } = await openHero(390, 844);
    try {
      await page.evaluate(() => {
        document.documentElement.style.scrollBehavior = "auto";
        window.scrollTo(0, 300);
      });
      await nextFrames(page);
      const state = await page.evaluate(() => {
        const wrap = document.querySelector<HTMLElement>("[data-hero-scroll]")!;
        const hero = document.querySelector<HTMLElement>("[data-section='hero']")!;
        const lap = document.querySelector<HTMLElement>("[data-hero-laptop]")!;
        const bar = document.querySelector<HTMLElement>("[data-hero-bar]")!;
        return {
          wrapHeight: wrap.offsetHeight,
          heroHeight: hero.offsetHeight,
          barSpace: bar.offsetHeight + parseFloat(getComputedStyle(bar).marginBottom),
          lapTransform: getComputedStyle(lap).transform,
        };
      });
      // No pin distance: the wrapper is just the hero plus the bar parked below it.
      expect(state.wrapHeight).toBe(state.heroHeight + state.barSpace);
      expect(state.lapTransform).toBe("none");
    } finally {
      await close();
    }
  });
});

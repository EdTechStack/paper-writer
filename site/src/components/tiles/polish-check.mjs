#!/usr/bin/env node
/**
 * Playwright acceptance checks for the 07b polish slice (tiles, tech hover, footer).
 * Serves the built site (`pnpm -C site build` first) on SITE_PORT (default 4321)
 * and writes the review snaps to `.context/07b/screens/`.
 */
import { spawn } from "node:child_process";
import { mkdirSync } from "node:fs";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";

const require = createRequire(import.meta.url);
const { chromium } = require("@playwright/test");

const siteDir = fileURLToPath(new URL("../../../", import.meta.url));
const outDir = fileURLToPath(new URL("../../../../.context/07b/screens/", import.meta.url));
mkdirSync(outDir, { recursive: true });

const port = Number(process.env.SITE_PORT ?? 4321);
const base = `http://localhost:${port}/paper-writer`;
const SHEETS = ["research", "notes", "writing", "history"];
const LAPTOPS = [
  [1280, 720],
  [1440, 900],
  [1512, 982],
];

const failures = [];
function check(ok, name, detail = "") {
  if (ok) console.log(`ok   ${name}`);
  else {
    failures.push(name);
    console.log(`FAIL ${name}${detail ? ` — ${detail}` : ""}`);
  }
}
const near = (a, b, eps = 2) => Math.abs(a - b) <= eps;

const server = spawn("pnpm", ["exec", "astro", "preview", "--ignore-lock", "--port", String(port)], {
  cwd: siteDir,
  stdio: "ignore",
  detached: true,
});
const browser = await chromium.launch();

try {
  for (let i = 0; i < 120; i++) {
    try {
      if ((await fetch(`${base}/`)).ok) break;
    } catch {}
    await new Promise((r) => setTimeout(r, 150));
  }

  // 1. Every sheet fits a laptop viewport without scrolling.
  for (const [width, height] of LAPTOPS) {
    const page = await browser.newPage({ viewport: { width, height } });
    for (const id of SHEETS) {
      await page.goto(`${base}/?sheet=${id}`, { waitUntil: "networkidle" });
      await page.evaluate(() => document.fonts.ready);
      await page.waitForTimeout(250);
      const m = await page.evaluate(() => {
        const dialog = document.querySelector(".tile-sheet");
        const panel = document.querySelector("[data-sheet-panel]");
        const pr = panel.getBoundingClientRect();
        const callouts = document.querySelector(".tile-sheet-callouts").getBoundingClientRect();
        const header = document.querySelector(".tile-sheet-header").getBoundingClientRect();
        const win = document.querySelector(".tile-sheet-window").getBoundingClientRect();
        return {
          open: dialog.open,
          innerW: innerWidth,
          innerH: innerHeight,
          top: pr.top,
          bottom: pr.bottom,
          left: pr.left,
          right: pr.right,
          calloutsBottom: callouts.bottom,
          headerTop: header.top,
          winH: win.height,
          dialogScrollH: dialog.scrollHeight,
          dialogClientH: dialog.clientHeight,
          panelScrollH: panel.scrollHeight,
          panelClientH: panel.clientHeight,
        };
      });
      const tag = `${id} @ ${width}x${height}`;
      check(m.open, `sheet opens (${tag})`);
      check(m.bottom <= m.innerH + 0.5 && m.top >= -0.5, `sheet fits height (${tag})`, `top ${m.top} bottom ${m.bottom} innerH ${m.innerH}`);
      check(m.left >= 0 && m.right <= m.innerW + 0.5, `sheet fits width (${tag})`);
      check(m.calloutsBottom <= m.bottom + 0.5, `callouts inside panel (${tag})`);
      check(m.headerTop >= m.top && m.winH > 100, `header and screenshot inside sheet (${tag})`);
      check(
        m.dialogScrollH <= m.dialogClientH + 1 && m.panelScrollH <= m.panelClientH + 1,
        `no scroll overflow (${tag})`,
        `dialog ${m.dialogScrollH}/${m.dialogClientH} panel ${m.panelScrollH}/${m.panelClientH}`,
      );
      if (width === 1440 || width === 1280) {
        await page.screenshot({ path: `${outDir}sheet-${id}-${width}x${height}.png` });
      }
    }
    await page.close();
  }

  // 2. Whole tile click, one interactive element, accessible name, focus ring.
  {
    const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
    await page.goto(`${base}/`, { waitUntil: "networkidle" });
    await page.evaluate(() => document.fonts.ready);
    await page.locator('[data-tile="research"]').scrollIntoViewIfNeeded();
    await page.waitForTimeout(800);
    const tile = page.locator('[data-tile="research"]');
    const info = await tile.evaluate((el) => ({
      tag: el.tagName,
      interactive: el.querySelectorAll("button, a, input, select, textarea").length,
      label: el.getAttribute("aria-label"),
      hasPopup: el.getAttribute("aria-haspopup"),
      pillTag: el.querySelector(".tile-learn")?.tagName,
    }));
    check(info.tag === "BUTTON", "tile itself is the button", JSON.stringify(info));
    check(info.interactive === 0, "one interactive element per tile");
    check(info.label === "Learn more about Research", "tile accessible name", String(info.label));
    check(info.pillTag === "SPAN", "pill stays as visual cue");
    await tile.focus();
    await page.keyboard.press("Tab");
    await page.keyboard.press("Shift+Tab");
    const focusRing = await tile.evaluate((el) => {
      const cs = getComputedStyle(el);
      return { visible: el.matches(":focus-visible"), width: cs.outlineWidth, style: cs.outlineStyle };
    });
    check(focusRing.visible && parseFloat(focusRing.width) >= 2 && focusRing.style !== "none", "tile focus ring visible", JSON.stringify(focusRing));
    // Click a corner far from the pill.
    const box = await tile.boundingBox();
    await page.mouse.click(box.x + 24, box.y + box.height - 24);
    await page.waitForTimeout(650);
    const opened = await page.evaluate(() => ({
      open: document.querySelector(".tile-sheet").open,
      title: document.querySelector("[data-sheet-panel] h2")?.textContent,
    }));
    check(opened.open && opened.title === "Research", "whole tile click opens its sheet", JSON.stringify(opened));
    await page.close();
  }

  // 3. Close: X, Escape, backdrop — overlay/dim/filter gone with the panel.
  async function sampleClose(page, action) {
    const sampling = page.evaluate(
      () =>
        new Promise((resolve) => {
          const dialog = document.querySelector(".tile-sheet");
          const frames = [];
          const start = performance.now();
          const tick = () => {
            const panel = document.querySelector("[data-sheet-panel]");
            const dim = document.querySelector("[data-sheet-dim]");
            frames.push({
              t: performance.now() - start,
              open: dialog.open,
              panel: !!panel,
              opacity: panel ? Number(getComputedStyle(panel).opacity) : null,
              filter: panel ? getComputedStyle(panel).backdropFilter : null,
              dim: dim ? Number(getComputedStyle(dim).opacity) : null,
              display: getComputedStyle(dialog).display,
              backdropBg: getComputedStyle(dialog, "::backdrop").backgroundColor,
              backdropFilter: getComputedStyle(dialog, "::backdrop").backdropFilter,
            });
            if ((!dialog.open && !panel) || performance.now() - start > 1500) resolve(frames);
            else requestAnimationFrame(tick);
          };
          requestAnimationFrame(tick);
        }),
    );
    await action();
    return sampling;
  }
  function closeFramesOk(label, frames) {
    const gone = frames.find((f) => !f.open && !f.panel);
    const lastPanel = [...frames].reverse().find((f) => f.panel);
    const after = frames.filter((f) => gone && f.t >= gone.t && (f.open || f.panel || (f.dim ?? 0) > 0.01 || f.backdropBg !== "rgba(0, 0, 0, 0)" || f.backdropFilter !== "none"));
    check(!!gone && !!lastPanel, `${label}: dialog closes`, `frames ${frames.length}`);
    check(lastPanel && lastPanel.opacity !== null && lastPanel.opacity <= 0.12, `${label}: panel fades out with dim`, `last opacity ${lastPanel?.opacity} dim ${lastPanel?.dim}`);
    check(gone && gone.dim === 0 && gone.backdropBg === "rgba(0, 0, 0, 0)" && gone.backdropFilter === "none", `${label}: backdrop clean in same frame`, JSON.stringify(gone));
    check(after.length === 0, `${label}: no overlay residue after close`, JSON.stringify(after.slice(0, 3)));
    check(gone && gone.t < 700, `${label}: close completes quickly`, `${gone?.t.toFixed(0)} ms`);
  }

  {
    const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
    await page.goto(`${base}/`, { waitUntil: "networkidle" });
    await page.evaluate(() => document.fonts.ready);
    await page.locator('[data-tile="research"]').scrollIntoViewIfNeeded();
    await page.waitForTimeout(800);

    await page.locator('[data-tile="research"]').click();
    await page.waitForTimeout(600);
    closeFramesOk("close X", await sampleClose(page, () => page.locator("[data-sheet-close]").click()));
    await page.waitForTimeout(120);

    await page.locator('[data-tile="notes"]').click();
    await page.waitForTimeout(600);
    closeFramesOk("close Escape", await sampleClose(page, () => page.keyboard.press("Escape")));
    await page.waitForTimeout(120);

    await page.locator('[data-tile="writing"]').click();
    await page.waitForTimeout(600);
    closeFramesOk("close backdrop", await sampleClose(page, () => page.mouse.click(24, 200)));
    await page.close();
  }

  // 4. Tech hover edge light (light + photo cells, reduced motion fallback).
  async function hoverChecks(reduced) {
    const context = await browser.newContext({
      viewport: { width: 1440, height: 900 },
      reducedMotion: reduced ? "reduce" : "no-preference",
    });
    const page = await context.newPage();
    await page.goto(`${base}/`, { waitUntil: "networkidle" });
    await page.evaluate(() => document.fonts.ready);
    await page.locator("[data-tech-grid]").scrollIntoViewIfNeeded();
    await page.waitForTimeout(700);
    for (const kind of ["light", "photo"]) {
      const selector =
        kind === "light"
          ? "[data-tech-cell]:not(:has(> div[aria-hidden='true']))"
          : "[data-tech-cell]:has(> div[aria-hidden='true'])";
      const cell = page.locator(selector).first();
      await cell.evaluate((el) => el.scrollIntoView({ block: "center", behavior: "instant" }));
      await page.waitForTimeout(150);
      const before = await cell.evaluate((el) => {
        const r = el.getBoundingClientRect();
        return { x: r.x, y: r.y, w: r.width, h: r.height, docH: document.documentElement.scrollHeight };
      });
      const x1 = before.x + before.w * 0.25;
      const y1 = before.y + 12;
      await page.mouse.move(x1, y1);
      await page.waitForTimeout(320);
      const hover = await cell.evaluate((el) => {
        const cs = getComputedStyle(el, "::after");
        const r = el.getBoundingClientRect();
        return {
          x: el.style.getPropertyValue("--light-x"),
          y: el.style.getPropertyValue("--light-y"),
          opacity: Number(cs.opacity),
          bg: cs.backgroundImage,
          edge: getComputedStyle(el).getPropertyValue("--edge-light").trim(),
          transition: cs.transitionDuration,
          rect: { x: r.x, y: r.y, w: r.width, h: r.height },
          docH: document.documentElement.scrollHeight,
        };
      });
      const tag = `${kind} cell${reduced ? " (reduced)" : ""}`;
      check(hover.opacity > 0.9, `${tag}: edge light visible on hover`, `opacity ${hover.opacity}`);
      check(Math.abs(hover.rect.x - before.x) < 0.01 && Math.abs(hover.rect.w - before.w) < 0.01 && hover.docH === before.docH, `${tag}: no layout shift or scale`);
      if (!reduced) {
        check(hover.bg.includes("radial-gradient"), `${tag}: radial highlight follows pointer`, hover.bg.slice(0, 80));
        check(near(parseFloat(hover.x), before.w * 0.25, 1) && near(parseFloat(hover.y), 12, 1), `${tag}: pointer vars track cursor`, `${hover.x},${hover.y}`);
        check(hover.edge === (kind === "photo" ? "255 255 255" : "0 113 227"), `${tag}: edge color per cell`, hover.edge);
        await page.mouse.move(before.x + before.w * 0.7, before.y + 30);
        await page.waitForTimeout(60);
        const moved = await cell.evaluate((el) => el.style.getPropertyValue("--light-x"));
        check(parseFloat(moved) > parseFloat(hover.x) + 10, `${tag}: highlight moves with pointer`, `${hover.x} → ${moved}`);
        await page.mouse.move(4, 4);
        await page.waitForTimeout(340);
        const left = await cell.evaluate((el) => Number(getComputedStyle(el, "::after").opacity));
        check(left < 0.05, `${tag}: edge light fades out on leave`, `opacity ${left}`);
      } else {
        check(hover.transition === "0s" && hover.bg.includes("linear-gradient"), `${tag}: static faint outline`, `transition ${hover.transition} bg ${hover.bg.slice(0, 60)}`);
        await page.mouse.move(before.x + before.w * 0.7, before.y + 30);
        await page.waitForTimeout(60);
        const moved = await cell.evaluate((el) => getComputedStyle(el, "::after").backgroundImage);
        check(moved === hover.bg, `${tag}: outline does not follow pointer`);
      }
    }
    await context.close();
  }
  await hoverChecks(false);
  await hoverChecks(true);

  // Tech hover snap (1440 wide, pointer on a light cell edge).
  {
    const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
    await page.goto(`${base}/`, { waitUntil: "networkidle" });
    await page.evaluate(() => document.fonts.ready);
    const section = page.locator('[data-section="technical"]');
    await section.scrollIntoViewIfNeeded();
    await page.waitForTimeout(700);
    const cell = page.locator("[data-tech-cell]:not(:has(> div[aria-hidden='true']))").first();
    await cell.evaluate((el) => el.scrollIntoView({ block: "center", behavior: "instant" }));
    await page.waitForTimeout(150);
    const box = await cell.boundingBox();
    if (box) await page.mouse.move(box.x + box.width * 0.5, box.y + box.height - 20);
    await page.waitForTimeout(300);
    await section.screenshot({ path: `${outDir}tech-hover.png` });
    await page.close();
  }

  // 5. Footer wordmark centred and never cut off.
  for (const width of [1280, 1440, 1512, 734, 390]) {
    const height = width <= 390 ? 844 : width <= 734 ? 900 : width === 1512 ? 982 : 900;
    const page = await browser.newPage({ viewport: { width, height } });
    await page.goto(`${base}/`, { waitUntil: "networkidle" });
    await page.evaluate(() => document.fonts.ready);
    await page.waitForTimeout(250);
    const m = await page.evaluate(() => {
      const el = document.querySelector('[data-section="footer"] [class*="wordmark"]');
      const r = el.getBoundingClientRect();
      const range = document.createRange();
      range.selectNodeContents(el);
      const tr = range.getBoundingClientRect();
      return {
        innerW: innerWidth,
        el: { left: r.left, right: r.right, center: r.left + r.width / 2 },
        text: { left: tr.left, right: tr.right, center: tr.left + tr.width / 2 },
      };
    });
    check(near(m.el.center, m.innerW / 2), `footer wordmark centred @ ${width}`, `el center ${m.el.center} vs ${m.innerW / 2}`);
    check(near(m.text.center, m.innerW / 2), `footer wordmark text centred @ ${width}`, `text center ${m.text.center}`);
    check(m.el.left >= 0 && m.el.right <= m.innerW && m.text.left >= 0 && m.text.right <= m.innerW, `footer wordmark not cut @ ${width}`, JSON.stringify(m));
    if (width === 1280 || width === 1512) {
      await page.locator('[data-section="footer"]').screenshot({ path: `${outDir}footer-w${width}.png` });
    }
    await page.close();
  }
} finally {
  await browser.close();
  try {
    process.kill(-server.pid, "SIGTERM");
  } catch {}
}

if (failures.length) {
  console.error(`\n${failures.length} check(s) failed:\n- ${failures.join("\n- ")}`);
  process.exit(1);
}
console.log("\nall polish checks passed");

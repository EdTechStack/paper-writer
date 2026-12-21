#!/usr/bin/env node
/**
 * Screenshot built pages or sections next to the Paper references.
 *
 * Syntax:
 *   pnpm -C site snap hero highlights          sections by data-section (element shot)
 *   pnpm -C site snap page:/ page:/roadmap/    full pages (full-page shot by default)
 *   pnpm -C site snap page:/?card=3            page query is passed through (also ?os=, ?sheet=, ?menu=)
 *   pnpm -C site snap page:/#downloads         hash is passed through
 *   pnpm -C site snap hero@600                 section at absolute page scroll y = 600 (viewport shot)
 *   pnpm -C site snap hero@600 --full          full-page shot at that page instead
 *   pnpm -C site snap page:/ --viewport        viewport-only shot of a page
 * Flags / env:
 *   --width=390 --height=844 --scale=2         viewport + DPR (also SNAP_SCALE)
 *   --full                                     force full-page screenshots
 *   --viewport                                 viewport-only for page targets
 *   SNAP_SCROLL=600                            legacy extra wheel scroll for section targets
 *
 * Writes <repo>/.context/07b/screens/<name>.png. Widths other than 1440 get a -w<width> suffix.
 * Serves dist/ with `astro preview` on $SITE_PORT (default 4321). Viewport 1440×900 default.
 */
import { spawn } from "node:child_process";
import { mkdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { chromium } from "@playwright/test";
import { parseSnapArgs, snapName, snapSuffix } from "./snap-args.mjs";

const usage = `usage: snap <section[@scroll]|page:/path[?query][#hash]>… [--width=N] [--height=N] [--scale=N] [--full] [--viewport]`;
let parsed;
try {
  parsed = parseSnapArgs(process.argv.slice(2), process.env);
} catch (error) {
  console.error(`snap: ${error.message}`);
  console.error(usage);
  process.exit(2);
}
const { options, targets } = parsed;
const port = Number(process.env.SITE_PORT ?? 4321);
const out = fileURLToPath(new URL("../../.context/07b/screens/", import.meta.url));
mkdirSync(out, { recursive: true });

const server = spawn("pnpm", ["exec", "astro", "preview", "--port", String(port)], {
  cwd: fileURLToPath(new URL("..", import.meta.url)),
  stdio: "ignore",
});
const base = `http://localhost:${port}/paper-writer`;
const settle = (page, ms = 400) => page.waitForTimeout(ms);

try {
  for (let i = 0; i < 100; i++) {
    try {
      if ((await fetch(`${base}/`)).ok) break;
    } catch {}
    await new Promise((r) => setTimeout(r, 150));
  }
  const browser = await chromium.launch();
  const page = await browser.newPage({
    viewport: { width: options.width, height: options.height },
    deviceScaleFactor: options.scale,
  });
  for (const target of targets) {
    const file = `${out}${snapName(target)}${snapSuffix(options)}.png`;
    const url = `${base}${target.path}`;
    await page.goto(url, { waitUntil: "networkidle" });
    await page.evaluate(() => document.fonts.ready);
    await settle(page, 300);

    if (target.kind === "page") {
      if (target.scroll !== null) await page.evaluate((y) => window.scrollTo(0, y), target.scroll);
      await settle(page);
      const fullPage = options.full || (!options.viewport && target.scroll === null);
      await page.screenshot({ path: file, fullPage });
    } else if (options.full) {
      if (target.scroll !== null) await page.evaluate((y) => window.scrollTo(0, y), target.scroll);
      await settle(page);
      await page.screenshot({ path: file, fullPage: true });
    } else if (target.scroll !== null) {
      await page.evaluate((y) => window.scrollTo(0, y), target.scroll);
      await settle(page);
      await page.screenshot({ path: file, fullPage: false });
    } else {
      const el = page.locator(`[data-section="${target.section}"]`).first();
      await el.scrollIntoViewIfNeeded();
      if (target.legacyScroll) {
        await page.mouse.wheel(0, target.legacyScroll);
        await settle(page);
      }
      await settle(page);
      await el.screenshot({ path: file });
    }
    console.log(`snap: ${file}`);
  }
  await browser.close();
} finally {
  server.kill();
}

#!/usr/bin/env node
/**
 * Menu screenshots for the 07b menus slice: Features menu resting on each
 * feature's last frame, the Highlights menu, and the mobile menu at 390 px.
 * Serves the built site on SITE_PORT (default 4321).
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
const FEATURES = ["research", "notes", "writing", "exports", "history"];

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
    await new Promise((resolve) => setTimeout(resolve, 150));
  }

  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
  for (const id of FEATURES) {
    await page.goto(`${base}/`, { waitUntil: "networkidle" });
    await page.evaluate(() => document.fonts.ready);
    await page.getByRole("button", { name: "Features", exact: true }).hover();
    await page.waitForSelector("#features-menu-panel");
    await page.locator(`#feature-tab-${id}`).hover();
    await page.waitForFunction(
      (name) => {
        const video = document.querySelector(`#feature-panel-${name} video`);
        return video instanceof HTMLVideoElement && video.ended;
      },
      id,
      { timeout: 8000 },
    );
    await page.waitForTimeout(350);
    const file = `${outDir}features-menu-${id}.png`;
    await page.screenshot({ path: file });
    console.log(`snap: ${file}`);
  }

  await page.goto(`${base}/`, { waitUntil: "networkidle" });
  await page.evaluate(() => document.fonts.ready);
  await page.getByRole("button", { name: "Highlights", exact: true }).hover();
  await page.waitForSelector("#highlights-menu-panel");
  await page.waitForTimeout(250);
  const highlightsFile = `${outDir}highlights-menu.png`;
  await page.screenshot({ path: highlightsFile });
  console.log(`snap: ${highlightsFile}`);

  const mobile = await browser.newPage({ viewport: { width: 390, height: 844 } });
  await mobile.goto(`${base}/`, { waitUntil: "networkidle" });
  await mobile.evaluate(() => document.fonts.ready);
  await mobile.getByRole("button", { name: "Open menu" }).click();
  await mobile.waitForSelector("#mobile-nav-panel");
  await mobile.waitForTimeout(250);
  const mobileFile = `${outDir}mobile-menu-390.png`;
  await mobile.screenshot({ path: mobileFile });
  console.log(`snap: ${mobileFile}`);
} finally {
  await browser.close();
  try {
    process.kill(-server.pid);
  } catch {
    server.kill();
  }
}

import { expect, test, type Page } from "@playwright/test";

const BASE = "/paper-writer/";
const HIGHLIGHT_LABELS = [
  "01 Library",
  "02 Reading",
  "03 Templates",
  "04 Writing",
  "05 Side by side",
  "06 Document Settings",
  "07 History",
];

async function gotoLanding(page: Page) {
  await page.goto(`${BASE}`, { waitUntil: "networkidle" });
  await page.evaluate(() => document.fonts.ready);
}

async function openFeatures(page: Page) {
  await page.getByRole("button", { name: "Features", exact: true }).hover();
  await expect(page.locator("#features-menu-panel")).toBeVisible();
}

async function openHighlightsMenu(page: Page) {
  await page.getByRole("button", { name: "Highlights", exact: true }).hover();
  await expect(page.locator("#highlights-menu-panel")).toBeVisible();
}

async function videoState(page: Page, id: string) {
  return page.evaluate((name) => {
    const video = document.querySelector<HTMLVideoElement>(`#feature-panel-${name} video`);
    if (!video) return null;
    return {
      time: video.currentTime,
      duration: video.duration,
      ended: video.ended,
      paused: video.paused,
      loop: video.loop,
      muted: video.muted,
      playsInline: video.playsInline,
      poster: video.getAttribute("poster"),
    };
  }, id);
}

async function activeCard(page: Page) {
  return page.locator('#highlights [aria-current="true"]').getAttribute("aria-label");
}

async function cardCenterError(page: Page, index: number) {
  return page.evaluate((i) => {
    const card = document.querySelectorAll("#highlights article")[i];
    if (!card) throw new Error(`missing card ${i + 1}`);
    const rect = card.getBoundingClientRect();
    return (rect.left + rect.right) / 2 - window.innerWidth / 2;
  }, index);
}

async function expectCentered(page: Page, index: number, timeout = 4000) {
  await expect
    .poll(async () => Math.abs(await cardCenterError(page, index)), { timeout })
    .toBeLessThanOrEqual(1);
}

test("feature media does not load before the menu opens, then all five load", async ({ page }) => {
  const media: string[] = [];
  page.on("request", (request) => {
    if (request.url().includes("/media/features/")) media.push(request.url());
  });
  await page.setViewportSize({ width: 1440, height: 900 });
  await gotoLanding(page);
  await page.waitForTimeout(300);

  expect(media).toEqual([]);
  await expect(page.locator("#features-menu-panel")).toHaveCount(0);
  await expect(page.locator("#features-menu-panel video")).toHaveCount(0);

  await openFeatures(page);
  await expect.poll(() => media.filter((url) => url.endsWith(".mp4")).length, { timeout: 4000 }).toBe(5);
  const videos = await page.evaluate(() =>
    Array.from(document.querySelectorAll<HTMLVideoElement>("#features-menu-panel video")).map((video) => ({
      src: video.getAttribute("src"),
      poster: video.getAttribute("poster"),
      muted: video.muted,
      playsInline: video.playsInline,
      loop: video.loop,
      fit: getComputedStyle(video).objectFit,
    })),
  );
  expect(videos).toHaveLength(5);
  for (const video of videos) {
    expect(video.src).toMatch(/\/media\/features\/(research|notes|writing|exports|history)\.mp4$/);
    expect(video.poster).toMatch(/\/media\/features\/(research|notes|writing|exports|history)-first\.webp$/);
    expect(video.muted).toBe(true);
    expect(video.playsInline).toBe(true);
    expect(video.loop).toBe(false);
    expect(video.fit).toBe("cover");
  }
});

test("features hover plays once, rests on the last frame, and switching restarts at 0", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await gotoLanding(page);
  await openFeatures(page);

  await expect.poll(async () => (await videoState(page, "writing"))?.time ?? 0).toBeGreaterThan(0.05);
  await expect.poll(async () => (await videoState(page, "writing"))?.ended, { timeout: 6000 }).toBe(true);
  const ended = await videoState(page, "writing");
  expect(ended?.paused).toBe(true);
  expect(Math.abs((ended?.time ?? 0) - (ended?.duration ?? 0))).toBeLessThan(0.1);
  await expect(page.locator("#feature-panel-writing video")).toHaveJSProperty("loop", false);
  await page.waitForTimeout(400);
  const rested = await videoState(page, "writing");
  expect(rested?.ended).toBe(true);
  expect(Math.abs((rested?.time ?? 0) - (ended?.time ?? 0))).toBeLessThan(0.05);

  // Slide stays opaque (no fade) and moves to Notes.
  const trackBefore = await page.locator("#features-menu-panel [class*=track]").evaluate((el) => getComputedStyle(el).transform);
  await page.getByRole("tab", { name: /NOTES/i }).hover();
  await expect
    .poll(() => page.locator("#feature-panel-notes video").evaluate((video) => (video as HTMLVideoElement).currentTime))
    .toBeLessThan(0.35);
  const notesStart = await videoState(page, "notes");
  expect(notesStart?.paused).toBe(false);
  expect(notesStart?.ended).toBe(false);
  const opacities = await page.locator("#features-menu-panel [role=tabpanel]").evaluateAll((panels) =>
    panels.map((panel) => getComputedStyle(panel).opacity),
  );
  expect(opacities.every((opacity) => opacity === "1")).toBe(true);
  const trackAfter = await page.locator("#features-menu-panel [class*=track]").evaluate((el) => getComputedStyle(el).transform);
  expect(trackAfter).not.toBe(trackBefore);
  await expect.poll(async () => (await videoState(page, "notes"))?.ended, { timeout: 6000 }).toBe(true);

  // Writing stayed on its last frame while Notes played.
  const writingLater = await videoState(page, "writing");
  expect(writingLater?.ended).toBe(true);
  expect(Math.abs((writingLater?.time ?? 0) - (ended?.time ?? 0))).toBeLessThan(0.05);

  // Coming back to Writing restarts it from 0.
  await page.getByRole("tab", { name: /WRITING/i }).hover();
  await expect
    .poll(() => page.locator("#feature-panel-writing video").evaluate((video) => (video as HTMLVideoElement).currentTime))
    .toBeLessThan(0.35);
  const writingRestart = await videoState(page, "writing");
  expect(writingRestart?.paused).toBe(false);
  expect(writingRestart?.ended).toBe(false);
});

test("feature items open tile sheets: Exports opens Writing, roadmap links open the matching sheet", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await gotoLanding(page);
  await openFeatures(page);
  await expect(page.getByRole("tab", { name: /EXPORTS/i })).toHaveAttribute("href", `${BASE}#features`);
  await page.getByRole("tab", { name: /EXPORTS/i }).click();

  await expect(page.locator("#features-menu-panel")).toHaveCount(0);
  await expect.poll(() => page.locator(".tile-sheet").evaluate((dialog) => (dialog as HTMLDialogElement).open)).toBe(true);
  await expect(page.locator("[data-sheet-panel] h2")).toHaveText("Writing");
  await expect.poll(() => page.evaluate(() => Math.round(document.getElementById("features")!.getBoundingClientRect().top))).toBeGreaterThanOrEqual(-2);
  await page.keyboard.press("Escape");
  await expect.poll(() => page.locator(".tile-sheet").evaluate((dialog) => (dialog as HTMLDialogElement).open)).toBe(false);

  // Enter on a focused feature item opens that sheet too.
  await openFeatures(page);
  await page.locator("#feature-tab-research").focus();
  await page.keyboard.press("Enter");
  await expect.poll(() => page.locator(".tile-sheet").evaluate((dialog) => (dialog as HTMLDialogElement).open)).toBe(true);
  await expect(page.locator("[data-sheet-panel] h2")).toHaveText("Research");
  await page.keyboard.press("Escape");
  await expect.poll(() => page.locator(".tile-sheet").evaluate((dialog) => (dialog as HTMLDialogElement).open)).toBe(false);

  await page.goto(`${BASE}roadmap/`, { waitUntil: "networkidle" });
  await page.addInitScript(() => {
    const record = { opened: false, animated: false };
    (window as unknown as { __sheetRecord: typeof record }).__sheetRecord = record;
    const check = () => {
      const dialog = document.querySelector<HTMLDialogElement>(".tile-sheet");
      const panel = document.querySelector<HTMLElement>("[data-sheet-panel]");
      if (!dialog?.open || !panel) return;
      record.opened = true;
      const style = getComputedStyle(panel);
      const identity = style.transform === "none" || /^matrix\(1, 0, 0, 1, 0, 0\)$/.test(style.transform);
      if (parseFloat(style.opacity) < 0.98 || !identity) record.animated = true;
    };
    new MutationObserver(check).observe(document, {
      subtree: true,
      childList: true,
      attributes: true,
      attributeFilter: ["open", "style"],
    });
    const tick = () => {
      check();
      requestAnimationFrame(tick);
    };
    requestAnimationFrame(tick);
  });
  await page.getByRole("button", { name: "Features", exact: true }).hover();
  await expect(page.locator("#features-menu-panel")).toBeVisible();
  await expect(page.getByRole("tab", { name: /RESEARCH/i })).toHaveAttribute("href", `${BASE}?sheet=research`);
  await page.getByRole("tab", { name: /RESEARCH/i }).click();

  await expect(page).toHaveURL(/\/paper-writer\/\?sheet=research$/);
  await expect.poll(() => page.locator(".tile-sheet").evaluate((dialog) => (dialog as HTMLDialogElement).open)).toBe(true);
  await expect(page.locator("[data-sheet-panel] h2")).toHaveText("Research");
  await expect.poll(() => page.evaluate(() => Math.round(document.getElementById("features")!.getBoundingClientRect().top))).toBeGreaterThanOrEqual(-2);
  const animated = await page.evaluate(
    () => (window as unknown as { __sheetRecord?: { opened: boolean; animated: boolean } }).__sheetRecord,
  );
  expect(animated?.animated).toBe(true);
});

test("highlights menu lists seven cards; item click slides with autoplay; #highlights-3 starts at card 3", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await gotoLanding(page);
  await openHighlightsMenu(page);
  const links = page.locator("#highlights-menu-panel a");
  await expect(links).toHaveCount(7);
  expect(await links.allTextContents()).toEqual(HIGHLIGHT_LABELS);
  await expect(page.locator("#highlights-menu-panel footer")).toHaveCount(0);

  await links.filter({ hasText: "05 Side by side" }).click();
  await expect(page.locator("#highlights-menu-panel")).toHaveCount(0);
  await expect.poll(() => activeCard(page)).toBe("Show card 5 of 7");
  await expectCentered(page, 4);
  await expect.poll(() => page.locator("#highlights [data-autoplaying]").getAttribute("data-autoplaying")).toBe("true");
  await expect.poll(() => activeCard(page), { timeout: 7500 }).toBe("Show card 6 of 7");
  await expectCentered(page, 5);

  await page.goto(`${BASE}#highlights-3`, { waitUntil: "networkidle" });
  await expect.poll(() => activeCard(page)).toBe("Show card 3 of 7");
  await expectCentered(page, 2);
  await expect.poll(() => page.evaluate(() => Math.round(document.getElementById("highlights")!.getBoundingClientRect().top))).toBeGreaterThanOrEqual(-2);
  await expect.poll(() => page.locator("#highlights [data-autoplaying]").getAttribute("data-autoplaying")).toBe("true");
  await expect.poll(() => activeCard(page), { timeout: 7500 }).toBe("Show card 4 of 7");
});

test("only one menu is open; labels toggle; keyboard moves focus, Escape returns it", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await gotoLanding(page);

  const featuresButton = page.getByRole("button", { name: "Features", exact: true });
  await featuresButton.hover();
  await expect(page.locator("#features-menu-panel")).toBeVisible();
  await page.getByRole("button", { name: "Highlights", exact: true }).hover();
  await expect(page.locator("#highlights-menu-panel")).toBeVisible();
  await expect(page.locator("#features-menu-panel")).toHaveCount(0);
  await featuresButton.hover();
  await expect(page.locator("#features-menu-panel")).toBeVisible();
  await expect(page.locator("#highlights-menu-panel")).toHaveCount(0);

  // Clicking the Highlights label opens its panel; clicking again closes it.
  const highlightsButton = page.getByRole("button", { name: "Highlights", exact: true });
  await highlightsButton.click();
  await expect(page.locator("#highlights-menu-panel")).toBeVisible();
  await highlightsButton.click();
  await expect(page.locator("#highlights-menu-panel")).toHaveCount(0);

  // Keyboard: Enter opens, ArrowDown moves, Escape closes and returns focus.
  await page.mouse.move(2, 2);
  await featuresButton.focus();
  await page.keyboard.press("Enter");
  await expect(page.locator("#features-menu-panel")).toBeVisible();
  await expect(page.locator("#feature-tab-writing")).toBeFocused();
  await page.keyboard.press("ArrowDown");
  await expect(page.locator("#feature-tab-exports")).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(page.locator("#features-menu-panel")).toHaveCount(0);
  await expect(featuresButton).toBeFocused();

  await highlightsButton.focus();
  await page.keyboard.press("Enter");
  await expect(page.locator("#highlights-menu-panel")).toBeVisible();
  await expect(page.locator("#highlights-menu-panel a").first()).toBeFocused();
  await page.keyboard.press("ArrowDown");
  await expect(page.locator("#highlights-menu-panel a").nth(1)).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(page.locator("#highlights-menu-panel")).toHaveCount(0);
  await expect(highlightsButton).toBeFocused();
});

test("highlight item links work from other pages and menus fit 1280x720, 734 and 390", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 720 });
  await page.goto(`${BASE}roadmap/`, { waitUntil: "networkidle" });
  await openHighlightsMenu(page);
  const panelBox = await page.locator("#highlights-menu-panel").boundingBox();
  expect(panelBox).not.toBeNull();
  expect(panelBox!.x).toBeGreaterThanOrEqual(0);
  expect(panelBox!.x + panelBox!.width).toBeLessThanOrEqual(1280);
  await expect(page.locator("#highlights-menu-panel a").first()).toHaveAttribute("href", `${BASE}#highlights-1`);
  await page.locator("#highlights-menu-panel a").filter({ hasText: "05 Side by side" }).click();
  await expect(page).toHaveURL(/\/paper-writer\/#highlights-5$/);
  await expect.poll(() => activeCard(page), { timeout: 6000 }).toBe("Show card 5 of 7");
  await expectCentered(page, 4);

  await openFeatures(page);
  const featuresBox = await page.locator("#features-menu-panel").boundingBox();
  expect(featuresBox).not.toBeNull();
  expect(featuresBox!.x).toBeGreaterThanOrEqual(0);
  expect(featuresBox!.x + featuresBox!.width).toBeLessThanOrEqual(1280);
  expect(featuresBox!.y + featuresBox!.height).toBeLessThanOrEqual(720);

  for (const width of [734, 390]) {
    await page.setViewportSize({ width, height: 844 });
    await page.goto(`${BASE}/`, { waitUntil: "networkidle" });
    await page.getByRole("button", { name: "Open menu" }).click();
    const panel = page.locator("#mobile-nav-panel");
    await expect(panel).toBeVisible();
    const box = await panel.boundingBox();
    expect(box).not.toBeNull();
    expect(box!.height).toBeGreaterThan(700);
    expect(box!.x).toBeGreaterThanOrEqual(0);
    expect(box!.x + box!.width).toBeLessThanOrEqual(width);
  }
});

test("reduced motion shows last-frame posters and never plays videos", async ({ browser }) => {
  const context = await browser.newContext({
    viewport: { width: 1440, height: 900 },
    reducedMotion: "reduce",
  });
  const page = await context.newPage();
  const media: string[] = [];
  page.on("request", (request) => {
    if (request.url().includes("/media/features/")) media.push(request.url());
  });
  await page.goto(`${BASE}`, { waitUntil: "networkidle" });
  await page.evaluate(() => document.fonts.ready);
  await openFeatures(page);
  await expect(page.locator("#features-menu-panel video")).toHaveCount(0);
  const posters = await page.locator("#features-menu-panel img").evaluateAll((images) =>
    images.map((image) => image.getAttribute("src")),
  );
  expect(posters).toHaveLength(5);
  for (const src of posters) expect(src).toMatch(/-last\.webp$/);
  await page.getByRole("tab", { name: /NOTES/i }).hover();
  await page.waitForTimeout(500);
  await expect(page.locator("#features-menu-panel video")).toHaveCount(0);
  expect(media.some((url) => url.endsWith(".mp4"))).toBe(false);

  await openHighlightsMenu(page);
  await expect(page.locator("#highlights-menu-panel a")).toHaveCount(7);
  await page.locator("#highlights-menu-panel a").filter({ hasText: "05 Side by side" }).click();
  await expectCentered(page, 4, 1500);
  await expect.poll(() => page.locator("#highlights [data-autoplaying]").getAttribute("data-autoplaying")).toBe("false");
  await context.close();
});

test("mobile menu opens sheets and highlight cards without videos", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await gotoLanding(page);
  await page.getByRole("button", { name: "Open menu" }).click();
  const panel = page.locator("#mobile-nav-panel");
  await expect(panel).toBeVisible();
  await expect(panel.locator("[data-feature]")).toHaveCount(5);
  await expect(panel.locator("[data-highlight]")).toHaveCount(7);
  await expect(panel.locator("[data-highlight]")).toHaveText(HIGHLIGHT_LABELS);
  await expect(page.locator("#features-menu-panel video")).toHaveCount(0);

  await panel.getByRole("link", { name: "Exports", exact: true }).click();
  await expect(panel).toBeHidden();
  await expect.poll(() => page.locator(".tile-sheet").evaluate((dialog) => (dialog as HTMLDialogElement).open), { timeout: 6000 }).toBe(true);
  await expect(page.locator("[data-sheet-panel] h2")).toHaveText("Writing");
  await page.keyboard.press("Escape");
  await expect.poll(() => page.locator(".tile-sheet").evaluate((dialog) => (dialog as HTMLDialogElement).open)).toBe(false);

  await page.getByRole("button", { name: "Open menu" }).click();
  await page.locator("#mobile-nav-panel").getByRole("link", { name: "05 Side by side", exact: true }).click();
  await expect(page.locator("#mobile-nav-panel")).toBeHidden();
  await expect.poll(() => activeCard(page), { timeout: 6000 }).toBe("Show card 5 of 7");
  await expectCentered(page, 4);
  await expect.poll(() => page.locator("#highlights [data-autoplaying]").getAttribute("data-autoplaying")).toBe("true");
});

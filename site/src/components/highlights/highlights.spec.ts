import { expect, test, type Page } from "@playwright/test";
import { AUTOPLAY_VISIBLE_RATIO } from "./carousel";

const VIEWPORTS = [
  { name: "1280x720", width: 1280, height: 720 },
  { name: "1440x900", width: 1440, height: 900 },
  { name: "1512x982", width: 1512, height: 982 },
  { name: "1920x1080", width: 1920, height: 1080 },
  { name: "734x720", width: 734, height: 720 },
  { name: "390x844", width: 390, height: 844 },
] as const;

async function scrollToSection(page: Page) {
  await page.evaluate(() => {
    const section = document.querySelector("#highlights");
    if (!section) throw new Error("missing highlights section");
    window.scrollTo({
      top: section.getBoundingClientRect().top + window.scrollY,
      behavior: "instant",
    });
  });
}

async function openHighlights(page: Page) {
  await page.goto("/paper-writer/", { waitUntil: "networkidle" });
  await page.evaluate(() => document.fonts.ready);
  await scrollToSection(page);
  await page.waitForFunction(
    () => document.querySelector('#highlights [data-ready="true"]') !== null,
  );
}

async function cardCenterError(page: Page, index: number) {
  return page.evaluate((i) => {
    const card = document.querySelectorAll("#highlights article")[i];
    if (!card) throw new Error(`missing card ${i + 1}`);
    const rect = card.getBoundingClientRect();
    return (rect.left + rect.right) / 2 - window.innerWidth / 2;
  }, index);
}

async function expectCentered(page: Page, index: number) {
  await expect
    .poll(async () => Math.abs(await cardCenterError(page, index)), { timeout: 4000 })
    .toBeLessThanOrEqual(1);
}

async function cardScrollPosition(page: Page, ratio: number) {
  await page.evaluate((visibleRatio) => {
    const card = document.querySelector("#highlights article");
    if (!card) throw new Error("missing card");
    const rect = card.getBoundingClientRect();
    const docTop = rect.top + window.scrollY;
    const cardTopInViewport = window.innerHeight - visibleRatio * rect.height;
    window.scrollTo({ top: docTop - cardTopInViewport, behavior: "instant" });
  }, ratio);
}

async function autoplaying(page: Page) {
  return page.locator("#highlights [data-autoplaying]").getAttribute("data-autoplaying");
}

for (const viewport of VIEWPORTS) {
  test(`dots centre every card and neighbours peek at viewport edges (${viewport.name})`, async ({
    page,
  }) => {
    await page.setViewportSize({ width: viewport.width, height: viewport.height });
    await openHighlights(page);

    for (let index = 0; index < 7; index++) {
      await page.getByRole("button", { name: `Show card ${index + 1} of 7` }).click();
      await expectCentered(page, index);

      const geometry = await page.evaluate((i) => {
        const section = document.querySelector("#highlights");
        const viewportEl = section?.querySelector('[role="region"] > div');
        const cards = document.querySelectorAll("#highlights article");
        if (!viewportEl) throw new Error("missing viewport");
        const vr = viewportEl.getBoundingClientRect();
        const active = cards[i]?.getBoundingClientRect();
        const next = cards[i + 1]?.getBoundingClientRect();
        const prev = cards[i - 1]?.getBoundingClientRect();
        return {
          width: window.innerWidth,
          viewLeft: vr.left,
          viewRight: vr.right,
          activeLeft: active?.left ?? NaN,
          activeRight: active?.right ?? NaN,
          next: next ? { left: next.left, right: next.right } : null,
          prev: prev ? { left: prev.left, right: prev.right } : null,
        };
      }, index);

      expect(Math.abs(geometry.viewLeft)).toBeLessThanOrEqual(0.5);
      expect(Math.abs(geometry.viewRight - geometry.width)).toBeLessThanOrEqual(0.5);
      expect(geometry.activeLeft).toBeGreaterThanOrEqual(-0.5);
      expect(geometry.activeRight).toBeLessThanOrEqual(geometry.width + 0.5);
      if (geometry.next) {
        expect(geometry.next.left).toBeLessThan(geometry.width - 1);
        expect(geometry.next.right).toBeGreaterThan(geometry.width);
      }
      if (geometry.prev) {
        expect(geometry.prev.left).toBeLessThan(0);
        expect(geometry.prev.right).toBeGreaterThan(1);
      }
    }
  });
}

test("clicking peeking neighbours moves to them", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await openHighlights(page);

  const y = await page.evaluate(() => {
    const card = document.querySelector("#highlights article");
    if (!card) throw new Error("missing card");
    const rect = card.getBoundingClientRect();
    return (rect.top + rect.bottom) / 2;
  });

  // Next card peeks in on the right edge.
  await page.mouse.click(1430, y);
  await expectCentered(page, 1);

  // Previous card peeks in on the left edge.
  await page.mouse.click(10, y);
  await expectCentered(page, 0);
});

test("arrows, drag and resize keep the active card centred", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 720 });
  await openHighlights(page);

  await page.getByRole("button", { name: "Show card 1 of 7" }).click();
  await expectCentered(page, 0);

  await page.keyboard.press("ArrowRight");
  await expectCentered(page, 1);
  await page.keyboard.press("ArrowLeft");
  await expectCentered(page, 0);

  const box = await page.evaluate(() => {
    const card = document.querySelector("#highlights article");
    if (!card) throw new Error("missing card");
    const rect = card.getBoundingClientRect();
    return { x: (rect.left + rect.right) / 2, y: (rect.top + rect.bottom) / 2 };
  });
  await page.mouse.move(box.x, box.y);
  await page.mouse.down();
  await page.mouse.move(box.x - 140, box.y, { steps: 6 });
  await page.mouse.up();
  await expectCentered(page, 1);

  await page.getByRole("button", { name: "Show card 4 of 7" }).click();
  await expectCentered(page, 3);

  await page.setViewportSize({ width: 1512, height: 982 });
  await expectCentered(page, 3);
  await page.setViewportSize({ width: 1440, height: 900 });
  await expectCentered(page, 3);
});

test("header, card and pager fit when scrolling to the section", async ({ page }) => {
  for (const viewport of VIEWPORTS) {
    await page.setViewportSize({ width: viewport.width, height: viewport.height });
    await openHighlights(page);
    const fit = await page.evaluate(() => {
      const section = document.querySelector("#highlights");
      const header = section?.querySelector("header");
      const card = section?.querySelector("article");
      const pager = section?.querySelector('[role="region"] > div:nth-of-type(2)');
      if (!header || !card || !pager) throw new Error("missing highlights parts");
      const rect = (el: Element) => {
        const r = el.getBoundingClientRect();
        return { top: r.top, bottom: r.bottom };
      };
      return {
        height: window.innerHeight,
        header: rect(header),
        card: rect(card),
        pager: rect(pager),
      };
    });
    expect(fit.header.top).toBeGreaterThanOrEqual(-0.5);
    expect(fit.header.bottom).toBeLessThanOrEqual(fit.height + 0.5);
    expect(fit.card.top).toBeGreaterThanOrEqual(fit.header.bottom - 0.5);
    expect(fit.card.bottom).toBeLessThanOrEqual(fit.height + 0.5);
    expect(fit.pager.top).toBeGreaterThanOrEqual(fit.card.bottom - 0.5);
    expect(fit.pager.bottom).toBeLessThanOrEqual(fit.height + 0.5);
  }
});

test("autoplay starts at the card visibility threshold and pauses on hover, focus and off screen", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });

  // Start below the threshold so the island hydrates while the card is only partly visible.
  await page.goto("/paper-writer/", { waitUntil: "networkidle" });
  await page.evaluate(() => document.fonts.ready);
  await cardScrollPosition(page, AUTOPLAY_VISIBLE_RATIO - 0.05);
  await page.waitForFunction(
    () => document.querySelector('#highlights [data-ready="true"]') !== null,
  );
  await expect.poll(() => autoplaying(page)).toBe("false");

  // Crossing 40 % starts autoplay as soon as the card is that far in view.
  await cardScrollPosition(page, AUTOPLAY_VISIBLE_RATIO + 0.05);
  await expect.poll(() => autoplaying(page)).toBe("true");

  // Off screen pauses it again.
  await page.evaluate(() => window.scrollTo({ top: 0, behavior: "instant" }));
  await expect.poll(() => autoplaying(page)).toBe("false");

  // Fully visible in the section, then hover and focus hold playback.
  await scrollToSection(page);
  await expect.poll(() => autoplaying(page)).toBe("true");
  const viewportBox = await page.locator("#highlights [role=region] > div").first().boundingBox();
  if (!viewportBox) throw new Error("missing viewport box");
  await page.mouse.move(viewportBox.x + viewportBox.width / 2, viewportBox.y + viewportBox.height / 2);
  await expect.poll(() => autoplaying(page)).toBe("false");
  await page.mouse.move(2, 2);
  await expect.poll(() => autoplaying(page)).toBe("true");

  await page.getByRole("button", { name: "Show card 2 of 7" }).focus();
  await expect.poll(() => autoplaying(page)).toBe("false");
  await page.evaluate(() => {
    (document.activeElement as HTMLElement | null)?.blur();
  });
  await expect.poll(() => autoplaying(page)).toBe("true");
});

test("reduced motion keeps autoplay off and slides jump", async ({ browser }) => {
  const context = await browser.newContext({
    viewport: { width: 1440, height: 900 },
    reducedMotion: "reduce",
  });
  const page = await context.newPage();
  await openHighlights(page);

  await expect.poll(() => autoplaying(page)).toBe("false");
  await expect(page.getByRole("button", { name: "Play highlights" })).toBeDisabled();

  await page.getByRole("button", { name: "Show card 4 of 7" }).click();
  await expect.poll(async () => Math.abs(await cardCenterError(page, 3)), { timeout: 1000 }).toBeLessThanOrEqual(1);
  await expect.poll(() => autoplaying(page)).toBe("false");
  await context.close();
});

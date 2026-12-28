/* global console */
// Builds extension/dev/states.html from the panel fixtures and the real panel renderer.
// Run: node extension/dev/build-states.mjs
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { JSDOM } from "jsdom";
import { createServer } from "vite";

const HERE = dirname(fileURLToPath(import.meta.url));
const EXT = resolve(HERE, "..");
const REPO = resolve(EXT, "..");

const dom = new JSDOM("<!doctype html><html><body></body></html>", { url: "http://localhost/" });
for (const key of ["window", "document", "Element", "HTMLElement", "Node", "Event", "KeyboardEvent", "ClipboardEvent", "DragEvent"]) {
  Object.defineProperty(globalThis, key, {
    configurable: true,
    writable: true,
    value: dom.window[key],
  });
}

const server = await createServer({
  configFile: false,
  root: EXT,
  logLevel: "error",
  server: { middlewareMode: true },
  appType: "custom",
});

let fixtures;
let createPanel;
try {
  ({ PANEL_FIXTURES: fixtures } = await server.ssrLoadModule("/src/panel/fixtures.ts"));
  ({ createPanel } = await server.ssrLoadModule("/src/panel/panel.ts"));
} finally {
  await server.close();
}

const noop = { save() {}, retry() {}, undo() {}, chooseProject() {}, dropFile() {}, paste() {}, show() {} };

function renderFixture(fixture) {
  const host = dom.window.document.createElement("div");
  const controller = createPanel(host, noop);
  controller.render(fixture.state);
  if (fixture.openMenu) {
    const button = host.querySelector("#project-btn");
    button.click();
    if (fixture.menuSecond) {
      const menu = host.querySelector("#project-menu");
      menu.dispatchEvent(new dom.window.KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true }));
    }
  }
  if (fixture.dragOverlay) controller.setDragOverlay(true);
  // The gallery is a still picture: show spinners as they look after their 300 ms delay.
  return host.innerHTML.replaceAll('class="spinner"', 'class="spinner is-visible"');
}

function css() {
  const files = [
    join(REPO, "ui/src/design/tokens.css"),
    join(REPO, "ui/src/design/typography.css"),
    join(REPO, "ui/src/design/base.css"),
    join(EXT, "src/panel/panel.css"),
  ];
  return files
    .map((file) => readFileSync(file, "utf8"))
    .join("\n")
    .replaceAll("url(\"/fonts/", "url(\"../../ui/public/fonts/")
    .replaceAll("url('/fonts/", "url('../../ui/public/fonts/");
}

const cards = fixtures
  .map((fixture) => {
    const width = fixture.width ?? 380;
    const markup = renderFixture(fixture);
    return `<section class="gallery-card" data-id="${fixture.id}" data-width="${width}">
  <h2 class="gallery-caption">${fixture.caption}</h2>
  <div class="panel-frame" style="width: ${width}px">${markup}</div>
</section>`;
  })
  .join("\n");

const galleryCss = `
body {
  margin: 0;
  padding: 48px 64px 64px;
  background: var(--c-canvas);
  color: var(--c-text);
  font-family: var(--f-ui);
  overflow: auto;
  min-height: 100vh;
  height: auto;
  -webkit-user-select: none;
  user-select: none;
}
.gallery {
  display: flex;
  flex-wrap: wrap;
  align-items: flex-start;
  gap: 28px;
}
.gallery-card {
  display: flex;
  flex-direction: column;
  gap: 12px;
  flex-shrink: 0;
}
.gallery-caption {
  margin: 0;
  font-size: 11px;
  line-height: 14px;
  font-weight: 600;
  letter-spacing: 0.06em;
  text-transform: uppercase;
  color: var(--c-text-3);
  white-space: nowrap;
}
.panel-frame .drag-overlay {
  position: absolute;
  inset: 0;
}
.panel-frame {
  flex-shrink: 0;
  height: 490px;
  border-radius: var(--r-tile);
  overflow: hidden;
  background: var(--c-bg);
  box-shadow: var(--sh-card);
}
body.single {
  padding: 24px;
  min-height: 0;
  height: auto;
  overflow: visible;
}
body.single .gallery {
  gap: 0;
}
`;

const script = `
(() => {
  const params = new URLSearchParams(location.search);
  const state = params.get("state");
  const width = params.get("width");
  if (!state && !width) return;
  document.body.classList.add("single");
  const cards = Array.from(document.querySelectorAll(".gallery-card"));
  for (const card of cards) {
    const keep = (!state || card.dataset.id === state) && (!width || card.dataset.width === width);
    card.hidden = !keep;
  }
})();
`;

const html = `<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <title>Paper Writer panel states</title>
    <style>
${css()}
${galleryCss}
    </style>
  </head>
  <body>
    <main class="gallery">
${cards}
    </main>
    <script>${script}</script>
  </body>
</html>
`;

writeFileSync(join(HERE, "states.html"), html);
console.log(`wrote ${fixtures.length} panel states to ${join(HERE, "states.html")}`);

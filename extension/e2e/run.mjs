// Real Chrome e2e test with a throwaway profile and local pages only.
// Run: node extension/e2e/run.mjs
import { spawn, execFileSync } from "node:child_process";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const EXT = resolve(HERE, "..");
const DIST = join(EXT, "dist");
const HOST = "io.github.edtechstack.paperwriter";
const EXT_ID = "fjhlbocfaobobhndogjbnaplkdfajkji";
const PORT = Number(process.env.PORT || 1553);
const BASE = `http://127.0.0.1:${PORT}`;

const CHROME =
  process.env.CHROME_PATH ||
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";

function logStep(name) {
  console.log(`ok - ${name}`);
}

function assert(condition, message) {
  if (!condition) throw new Error(message);
}

const sleep = (ms) => new Promise((resolveSleep) => setTimeout(resolveSleep, ms));

function makePdf(text) {
  const content = `BT /F1 24 Tf 72 100 Td (${text}) Tj ET`;
  const objects = [
    "<< /Type /Catalog /Pages 2 0 R >>",
    "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 200] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>",
    `<< /Length ${content.length} >>\nstream\n${content}\nendstream`,
    "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
  ];
  const parts = [];
  let offset = 0;
  const add = (value) => {
    const buffer = Buffer.from(value, "latin1");
    parts.push(buffer);
    offset += buffer.length;
  };
  add("%PDF-1.4\n");
  const offsets = [];
  objects.forEach((object, index) => {
    offsets.push(offset);
    add(`${index + 1} 0 obj\n${object}\nendobj\n`);
  });
  const xref = offset;
  add(`xref\n0 ${objects.length + 1}\n0000000000 65535 f \n`);
  for (const value of offsets) add(`${String(value).padStart(10, "0")} 00000 n \n`);
  add(`trailer\n<< /Size ${objects.length + 1} /Root 1 0 R >>\nstartxref\n${xref}\n%%EOF\n`);
  return Buffer.concat(parts);
}

function page(title, meta, body = "") {
  const tags = Object.entries(meta)
    .map(([key, values]) => {
      const list = Array.isArray(values) ? values : [values];
      return list.map((value) => `<meta name="${key}" content="${value}">`).join("\n");
    })
    .join("\n");
  return `<!doctype html><html><head><meta charset="utf-8"><title>${title}</title>\n${tags}\n</head><body>${body}</body></html>`;
}

function makeServer(version) {
  const pdfs = {
    "/pdf/arxiv.pdf": makePdf("arXiv test paper"),
    "/pdf/bert.pdf": makePdf("BERT test paper"),
    "/pdf/mdpi.pdf": makePdf("MDPI test paper"),
    "/pdf/neurips.pdf": makePdf("NeurIPS test paper"),
  };
  const pages = {
    "/arxiv.html": page("Attention Is All You Need", {
      citation_title: "Attention Is All You Need",
      citation_author: ["Vaswani, Ashish", "Shazeer, Noam", "Parmar, Niki"],
      citation_publication_date: "2017/06/12",
      citation_doi: "10.48550/arXiv.1706.03762",
      citation_arxiv_id: "1706.03762",
      citation_pdf_url: `${BASE}/pdf/arxiv.pdf`,
    }),
    "/bert.html": page("BERT: Pre-training", {
      citation_title: "BERT: Pre-training of Deep Bidirectional Transformers",
      citation_author: ["Devlin, Jacob", "Chang, Ming-Wei"],
      citation_publication_date: "2019/06",
      citation_doi: "10.18653/v1/N19-1423",
      citation_pdf_url: `${BASE}/pdf/bert.pdf`,
    }),
    "/mdpi.html": page("Fastai: A Layered API for Deep Learning", {
      citation_title: "Fastai: A Layered API for Deep Learning",
      citation_author: ["Howard, Jeremy", "Gugger, Sylvain"],
      citation_publication_date: "2020/02/11",
      citation_doi: "10.3390/info11020108",
    }),
    "/neurips.html": page(
      "Attention is All you Need",
      {
        citation_title: "Attention is All you Need",
        citation_author: ["Ashish Vaswani", "Noam Shazeer"],
        citation_publication_date: "2017",
      },
      `<a id="pdf-link" href="/pdf/neurips.pdf" target="_blank" rel="opener">PDF</a>`,
    ),
    "/empty.html": `<!doctype html><html><head><meta charset="utf-8"><title>Empty page</title><title>Empty</title></head><body>Nothing here.</body></html>`,
  };
  return createServer((request, response) => {
    const url = new URL(request.url ?? "/", BASE);
    if (url.pathname === "/slow.html") {
      response.writeHead(200, { "content-type": "text/html; charset=utf-8", "cache-control": "no-store" });
      response.write(
        `<!doctype html><html><head><meta charset="utf-8"><title>Slow Page Paper</title></head><body><p>Loading slowly...</p>`,
      );
      setTimeout(() => {
        response.end(
          `<meta name="citation_title" content="Slow Page Paper"><meta name="citation_author" content="Slow, Author"><meta name="citation_publication_date" content="2024"><meta name="citation_doi" content="10.5555/slow.page"></head><body></body></html>`,
        );
      }, 3500);
      return;
    }
    if (url.pathname === "/version.json") {
      response.writeHead(200, { "content-type": "application/json" });
      response.end(JSON.stringify({ version }));
      return;
    }
    const pdf = pdfs[url.pathname];
    if (pdf) {
      response.writeHead(200, {
        "content-type": "application/pdf",
        "content-length": String(pdf.length),
        "cache-control": "no-store",
      });
      response.end(pdf);
      return;
    }
    const html = pages[url.pathname];
    if (html) {
      response.writeHead(200, { "content-type": "text/html; charset=utf-8", "cache-control": "no-store" });
      response.end(html);
      return;
    }
    response.writeHead(404, { "content-type": "text/plain" });
    response.end("not found");
  });
}

class Chrome {
  constructor(runDir, name, withHelper, version) {
    this.profile = join(runDir, `${name}-profile`);
    mkdirSync(this.profile, { recursive: true });
    this.logPath = join(runDir, `${name}-helper.log`);
    this.buffer = "";
    this.nextId = 0;
    this.waiting = new Map();
    this.panelTargetId = null;
    this.panelSession = null;
    this.tabTargetId = null;
    this.tabSession = null;

    if (withHelper) {
      const hosts = join(this.profile, "NativeMessagingHosts");
      mkdirSync(hosts, { recursive: true });
      const quote = (value) => `'${String(value).replaceAll("'", "'\\''")}'`;
      const wrapper = join(runDir, `${name}-helper.sh`);
      writeFileSync(
        wrapper,
        `#!/bin/sh\nPW_HELPER_LOG=${quote(this.logPath)} PW_HELPER_VERSION=${quote(version)} exec ${quote(process.execPath)} ${quote(join(HERE, "helper.mjs"))}\n`,
      );
      chmodSync(wrapper, 0o755);
      writeFileSync(
        join(hosts, `${HOST}.json`),
        JSON.stringify(
          {
            name: HOST,
            description: "Paper Writer e2e helper",
            path: wrapper,
            type: "stdio",
            allowed_origins: [`chrome-extension://${EXT_ID}/`],
          },
          null,
          2,
        ),
      );
    }

    const args = [
      `--user-data-dir=${this.profile}`,
      "--remote-debugging-pipe",
      "--enable-unsafe-extension-debugging",
      "--no-first-run",
      "--no-default-browser-check",
      "--use-mock-keychain",
      "--disable-background-timer-throttling",
      "--window-size=1100,800",
      "about:blank",
    ];
    this.child = spawn(CHROME, args, { detached: true, stdio: ["ignore", "ignore", "ignore", "pipe", "pipe"] });
    this.child.on("error", (error) => {
      for (const [id, waiter] of this.waiting) {
        this.waiting.delete(id);
        waiter.reject(error);
      }
    });
    this.child.stdio[4].on("data", (chunk) => {
      this.buffer += chunk.toString("utf8");
      let index;
      while ((index = this.buffer.indexOf("\0")) >= 0) {
        const raw = this.buffer.slice(0, index);
        this.buffer = this.buffer.slice(index + 1);
        if (!raw) continue;
        let message;
        try {
          message = JSON.parse(raw);
        } catch {
          continue;
        }
        if (message.id) {
          const waiter = this.waiting.get(message.id);
          if (!waiter) continue;
          this.waiting.delete(message.id);
          if (message.error) waiter.reject(new Error(JSON.stringify(message.error)));
          else waiter.resolve(message.result);
        }
      }
    });
  }

  cdp(method, params = {}, sessionId) {
    return new Promise((resolveCall, rejectCall) => {
      const id = ++this.nextId;
      this.waiting.set(id, { resolve: resolveCall, reject: rejectCall });
      const message = { id, method, params };
      if (sessionId) message.sessionId = sessionId;
      this.child.stdio[3].write(JSON.stringify(message) + "\0");
    });
  }

  async targets() {
    return (await this.cdp("Target.getTargets")).targetInfos;
  }

  async attach(targetId) {
    const result = await this.cdp("Target.attachToTarget", { targetId, flatten: true });
    return result.sessionId;
  }

  async evaluate(sessionId, expression, userGesture = false) {
    const result = await this.cdp(
      "Runtime.evaluate",
      { expression, userGesture, awaitPromise: true, returnByValue: true },
      sessionId,
    );
    if (result.exceptionDetails) {
      throw new Error(result.exceptionDetails.exception?.description ?? result.exceptionDetails.text ?? "eval failed");
    }
    return result.result?.value;
  }

  async waitBackground(timeout = 5000) {
    const start = Date.now();
    while (Date.now() - start < timeout) {
      const targets = await this.targets();
      const worker = targets.find((target) => target.type === "service_worker" && target.url.includes(EXT_ID));
      if (worker) {
        try {
          const session = await this.attach(worker.targetId);
          const ready = await this.evaluate(session, "String(chrome.action.onClicked.hasListeners())", true);
          if (ready === "true") return;
        } catch {
          // worker still starting
        }
      }
      await sleep(100);
    }
    throw new Error("Extension background did not become ready");
  }

  async init() {
    await this.cdp("Extensions.loadUnpacked", { path: DIST }).then((result) => {
      this.id = result.id;
      if (this.id !== EXT_ID) throw new Error(`extension id mismatch: ${this.id}`);
    });
    await this.waitBackground();
    const targets = await this.targets();
    const tab = targets.find((target) => target.type === "page");
    if (!tab) throw new Error("No initial tab");
    this.tabTargetId = tab.targetId;
    this.tabSession = await this.attach(tab.targetId);
  }

  async waitForPanelTarget(timeout = 10000) {
    const start = Date.now();
    while (Date.now() - start < timeout) {
      const targets = await this.targets();
      const panel = targets.find((target) => target.url.includes("panel.html"));
      if (panel) return panel.targetId;
      await sleep(100);
    }
    throw new Error("Panel target did not open");
  }

  async openPanel() {
    if (this.panelSession) return;
    this.panelTargetId = await this.waitForPanelTarget();
    this.panelSession = await this.attach(this.panelTargetId);
    await this.waitPanel(() => true);
  }

  async triggerAction() {
    const targets = (await this.cdp("Target.getTargets", { filter: [{ type: "tab" }] })).targetInfos;
    const tab = targets.find((target) => target.url.startsWith(BASE)) ?? targets.find((target) => target.url.startsWith("http"));
    if (!tab) throw new Error("No tab target found for action");
    await this.cdp("Extensions.triggerAction", { id: this.id, targetId: tab.targetId });
    await this.openPanel();
  }

  async navigate(url) {
    await this.cdp("Page.navigate", { url }, this.tabSession);
    const start = Date.now();
    while (Date.now() - start < 10000) {
      try {
        const ready = await this.evaluate(
          this.tabSession,
          `location.href === ${JSON.stringify(url)} && document.readyState === "complete"`,
        );
        if (ready) return;
      } catch {
        // navigation still replacing the document
      }
      await sleep(120);
    }
    throw new Error(`Navigation timed out: ${url}`);
  }

  async panelState() {
    if (!this.panelSession) throw new Error("panel not open");
    const text = await this.evaluate(
      this.panelSession,
      `document.getElementById("state-json") ? document.getElementById("state-json").textContent : ""`,
    );
    if (!text) return null;
    return JSON.parse(text);
  }

  async waitPanel(predicate, description = "panel state", timeout = 12000) {
    const start = Date.now();
    let last = null;
    while (Date.now() - start < timeout) {
      try {
        const state = await this.panelState();
        if (state) {
          last = state;
          if (predicate(state)) return state;
        }
      } catch {
        // panel may still be loading
      }
      await sleep(100);
    }
    throw new Error(`Panel wait failed (${description}); last=${JSON.stringify(last)?.slice(0, 1200)}`);
  }

  readLog() {
    if (!existsSync(this.logPath)) return [];
    const entries = [];
    for (const line of readFileSync(this.logPath, "utf8").split("\n")) {
      if (!line.trim()) continue;
      try {
        entries.push(JSON.parse(line));
      } catch {
        // partial write while helper is writing
      }
    }
    return entries;
  }

  async waitLog(predicate, description = "helper log", timeout = 12000) {
    const start = Date.now();
    let last = [];
    while (Date.now() - start < timeout) {
      last = this.readLog();
      if (predicate(last)) return last;
      await sleep(100);
    }
    throw new Error(`Log wait failed (${description}); entries=${JSON.stringify(last).slice(0, 1200)}`);
  }

  async close() {
    if (this.closed) return;
    this.closed = true;
    if (typeof this.child.pid === "number") {
      try {
        process.kill(-this.child.pid, "SIGKILL");
      } catch {
        try {
          this.child.kill("SIGKILL");
        } catch {
          // already gone
        }
      }
    }
    await sleep(250);
  }
}

async function clickPanelButton(chrome, id) {
  await chrome.evaluate(chrome.panelSession, `document.getElementById(${JSON.stringify(id)}).click()`);
}

async function main() {
  if (!existsSync(CHROME)) throw new Error(`Chrome not found at ${CHROME} (set CHROME_PATH)`);
  execFileSync(process.execPath, [join(EXT, "scripts", "build.mjs")], { cwd: EXT, stdio: "inherit" });
  const builtManifest = JSON.parse(readFileSync(join(DIST, "manifest.json"), "utf8"));
  const version = builtManifest.version_name ?? builtManifest.version;

  const runDir = mkdtempSync(join(tmpdir(), "pw14-e2e-"));
  const dropPdf = join(runDir, "drop.pdf");
  writeFileSync(dropPdf, makePdf("Dropped test paper"));
  const server = makeServer(version);
  await new Promise((resolveListen, rejectListen) => {
    server.once("error", rejectListen);
    server.listen(PORT, "127.0.0.1", resolveListen);
  });

  const chromes = [];
  let mainChrome;
  let missingChrome;
  try {
    mainChrome = new Chrome(runDir, "main", true, version);
    chromes.push(mainChrome);
    await mainChrome.init();
    await mainChrome.waitLog(
      (entries) => entries.filter((entry) => entry.type === "hello").length >= 1,
      "background hello without a click",
    );
    await sleep(250);
    const startupHellos = mainChrome.readLog().filter((entry) => entry.type === "hello");
    assert(startupHellos.length === 1, `expected one background hello, got ${startupHellos.length}`);
    assert(startupHellos[0]?.browser === "chrome", `background hello browser was ${startupHellos[0]?.browser}`);
    logStep("background sends one hello without a click");
    await mainChrome.navigate(`${BASE}/arxiv.html`);
    await mainChrome.triggerAction();
    await mainChrome.waitPanel(
      (state) => state.app === "running" && state.view.kind === "saved" && state.view.item.pdf === "ok",
      "click saves arXiv",
    );
    let log = mainChrome.readLog();
    const arxivSave = log.find((entry) => entry.type === "save" && entry.page?.title === "Attention Is All You Need");
    assert(arxivSave, "arXiv save request missing");
    assert(arxivSave.pdf && arxivSave.pdf.bytes > 0, "arXiv save had no PDF");
    assert(log.some((entry) => entry.type === "pdf" && entry.header === "%PDF-"), "PDF bytes did not arrive");
    assert(log.filter((entry) => entry.type === "save").length === 1, "expected one save after click");
    logStep("click icon saves paper with PDF");

    const arxivSaved = await mainChrome.panelState();
    assert(arxivSaved.view.kind === "saved" && arxivSaved.view.item.entry === "ok", "entry not saved");
    assert(arxivSaved.view.item.outcome === "added", "outcome not added");

    // Next page: only shows, never saves.
    await mainChrome.navigate(`${BASE}/bert.html`);
    await mainChrome.waitPanel(
      (state) => state.view.kind === "found" && state.view.paper.title?.startsWith("BERT"),
      "BERT found on next page",
    );
    await sleep(1200);
    const bertState = await mainChrome.panelState();
    assert(bertState.view.kind === "found", `next page should only show, got ${bertState.view.kind}`);
    assert(
      mainChrome.readLog().filter((entry) => entry.type === "save").length === 1,
      "browsing saved the next page",
    );
    logStep("next page only shows");

    // Same-tab PDF: save MDPI-like page (no PDF link), then its PDF in the same tab joins.
    await mainChrome.navigate(`${BASE}/mdpi.html`);
    await mainChrome.waitPanel(
      (state) => state.view.kind === "found" && state.view.paper.title?.startsWith("Fastai"),
      "MDPI found",
    );
    await clickPanelButton(mainChrome, "save");
    const mdpiSaved = await mainChrome.waitPanel(
      (state) => state.view.kind === "saved" && state.view.paper.title?.startsWith("Fastai"),
      "MDPI saved",
    );
    assert(mdpiSaved.view.item.pdf === "missing", "MDPI should save entry only");
    const mdpiItem = mdpiSaved.view.item.item;
    await mainChrome.waitLog(
      (entries) => entries.filter((entry) => entry.type === "save").length === 2,
      "MDPI save posted",
    );
    await mainChrome.navigate(`${BASE}/pdf/mdpi.pdf`);
    await mainChrome.waitPanel(
      (state) =>
        state.view.kind === "saved" &&
        state.view.item.item === mdpiItem &&
        state.view.item.pdf === "ok" &&
        state.view.item.outcome === "pdf-added" &&
        state.view.paper.joined === true,
      "same-tab PDF joined",
    );
    await mainChrome.waitLog(
      (entries) =>
        entries.some((entry) => entry.type === "save" && entry.item === mdpiItem && entry.pdf?.bytes > 0) &&
        entries.some((entry) => entry.type === "pdf" && entry.item === mdpiItem),
      "same-tab PDF save posted",
    );
    logStep("PDF in the same tab joins its paper");

    // New-tab PDF: save NeurIPS-like page, open its PDF link in a new tab; it joins by itself.
    await mainChrome.navigate(`${BASE}/neurips.html`);
    await mainChrome.waitPanel(
      (state) => state.view.kind === "found" && state.view.paper.title === "Attention is All you Need",
      "NeurIPS found",
    );
    await clickPanelButton(mainChrome, "save");
    const neuripsSaved = await mainChrome.waitPanel(
      (state) => state.view.kind === "saved" && state.view.paper.title === "Attention is All you Need",
      "NeurIPS saved",
    );
    assert(neuripsSaved.view.item.pdf === "missing", "NeurIPS should save entry only");
    const neuripsItem = neuripsSaved.view.item.item;
    await mainChrome.evaluate(mainChrome.tabSession, `document.getElementById("pdf-link").click()`, true);
    await mainChrome.waitPanel(
      (state) =>
        state.view.kind === "saved" &&
        state.view.item.item === neuripsItem &&
        state.view.item.pdf === "ok" &&
        state.view.item.outcome === "pdf-added" &&
        state.view.paper.joined === true,
      "new-tab PDF joined",
      15000,
    );
    await mainChrome.waitLog(
      (entries) =>
        entries.some((entry) => entry.type === "save" && entry.item === neuripsItem && entry.pdf?.bytes > 0),
      "new-tab PDF save posted",
    );
    logStep("PDF in a new tab joins its paper");

    // Drop: back to the original tab on an empty page, drop a PDF on the panel.
    await mainChrome.cdp("Target.activateTarget", { targetId: mainChrome.tabTargetId });
    await mainChrome.navigate(`${BASE}/empty.html`);
    await mainChrome.waitPanel((state) => state.view.kind === "none", "empty page");
    const rect = JSON.parse(
      await mainChrome.evaluate(
        mainChrome.panelSession,
        `(() => { const r = document.getElementById("drop").getBoundingClientRect(); return JSON.stringify({ x: r.left + r.width / 2, y: r.top + r.height / 2 }); })()`,
      ),
    );
    const dragData = { items: [], files: [dropPdf], dragOperationsMask: 1 };
    for (const type of ["dragEnter", "dragOver", "drop"]) {
      await mainChrome.cdp(
        "Input.dispatchDragEvent",
        { type, x: rect.x, y: rect.y, data: dragData },
        mainChrome.panelSession,
      );
    }
    const dropped = await mainChrome.waitPanel(
      (state) =>
        state.view.kind === "saved" &&
        state.view.paper.pdf === "dropped" &&
        state.view.item.pdf === "ok",
      "dropped PDF saved",
    );
    assert(dropped.view.item.entry === "ok", "dropped PDF has no entry");
    await mainChrome.waitLog(
      (entries) =>
        entries.some(
          (entry) => entry.type === "save" && entry.page === null && entry.pasted === null && entry.pdf?.bytes > 0,
        ) && entries.some((entry) => entry.type === "pdf" && entry.header === "%PDF-"),
      "drop save posted",
    );
    logStep("dropped PDF saves");

    // Slow page: click the icon while the page is still loading; it saves on complete.
    await mainChrome.cdp("Page.navigate", { url: `${BASE}/slow.html` }, mainChrome.tabSession);
    await sleep(120);
    await mainChrome.triggerAction();
    const slowSaved = await mainChrome.waitPanel(
      (state) => state.view.kind === "saved" && state.view.paper.title === "Slow Page Paper",
      "slow page click saved after load",
      15000,
    );
    assert(slowSaved.view.kind === "saved", "slow page should be saved");
    await mainChrome.waitLog(
      (entries) => entries.some((entry) => entry.type === "save" && entry.page?.title === "Slow Page Paper"),
      "slow page save posted",
    );
    logStep("click while slow page loads saves after complete");

    await mainChrome.close();

    // Helper missing: no native messaging registration in this throwaway profile.
    missingChrome = new Chrome(runDir, "missing", false, version);
    chromes.push(missingChrome);
    await missingChrome.init();
    await missingChrome.navigate(`${BASE}/arxiv.html`);
    await missingChrome.triggerAction();
    const missingState = await missingChrome.waitPanel(
      (state) => state.app === "not-found" && state.view.kind === "failed",
      "helper missing shows app not found",
      8000,
    );
    assert(
      missingState.view.kind === "failed" &&
        missingState.view.paper.title === "Attention Is All You Need" &&
        missingState.view.message.includes("Open Paper Writer"),
      "helper missing keeps the read page and gives a clear message",
    );
    const appLink = await missingChrome.evaluate(
      missingChrome.panelSession,
      `document.querySelector(".panel") ? document.querySelector(".panel").dataset.app : ""`,
    );
    assert(appLink === "not-found", "panel should say app not found");
    logStep("helper missing shows app not found");
    await missingChrome.close();

    console.log("e2e passed");
  } finally {
    for (const chrome of chromes) await chrome.close();
    if (typeof server.closeAllConnections === "function") server.closeAllConnections();
    await new Promise((resolveClose) => server.close(resolveClose));
    await sleep(300);
    rmSync(runDir, { recursive: true, force: true });
  }
}

main().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});

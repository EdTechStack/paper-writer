import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { MAX_PDF_BYTES, type PanelPdf } from "./pdf";
import type { ItemState, Request, SaveRequest } from "./protocol";
import { createSession, type Session } from "./session";
import { HelperError } from "./client";
import {
  FakeChrome,
  FakeHelper,
  FakeStorage,
  deferred,
  fakeFile,
  makeItem,
  pageData,
  pdfBytes,
  type FakeTab,
  type PageSpec,
} from "./test-helpers";
import type { PanelState } from "./model";
import { isUlid } from "./ulid";

let clock = 1_700_000_000_000;
const sessions: Session[] = [];

beforeEach(() => {
  vi.useFakeTimers();
  clock = 1_700_000_000_000;
});

afterEach(() => {
  for (const session of sessions.splice(0)) session.dispose();
  vi.clearAllTimers();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

async function settle(rounds = 12): Promise<void> {
  for (let i = 0; i < rounds; i++) await Promise.resolve();
}

function articleTab(id: number, url: string, spec: PageSpec = {}, active = false): FakeTab {
  return {
    id,
    windowId: 1,
    active,
    url,
    title: spec.title ?? "Attention Is All You Need",
    status: "complete",
    page: pageData(url, spec),
  };
}

function emptyTab(id: number, url = "https://example.org/empty", active = false): FakeTab {
  return { id, windowId: 1, active, url, title: "Empty", status: "complete" };
}

interface EnvOptions {
  sessionStore?: FakeStorage;
  helper?: FakeHelper;
  tabs?: FakeTab[];
  panelFetch?: Map<string, PanelPdf>;
  now?: () => number;
  fetchImpl?: typeof fetch;
}

function makeEnv(options: EnvOptions = {}) {
  const sessionStore = options.sessionStore ?? new FakeStorage();
  const defaultTab = articleTab(
    1,
    "https://arxiv.org/abs/1706.03762",
    { title: "Attention Is All You Need", pdf: null },
    true,
  );
  const chrome = new FakeChrome({ session: sessionStore, tabs: options.tabs ?? [defaultTab] });
  const helper = options.helper ?? new FakeHelper();
  const panelFetch = options.panelFetch ?? new Map<string, PanelPdf>();
  const fetchImpl =
    options.fetchImpl ??
    ((async (input: RequestInfo | URL) => {
      const url = typeof input === "string" ? input : input instanceof URL ? input.toString() : input.url;
      const response = panelFetch.get(url);
      if (!response) throw new Error("Failed to fetch");
      return {
        status: response.status,
        headers: { get: (name: string) => (name.toLowerCase() === "content-type" ? response.type : null) },
        arrayBuffer: async () =>
          response.bytes.buffer.slice(
            response.bytes.byteOffset,
            response.bytes.byteOffset + response.bytes.byteLength,
          ),
      } as Response;
    }) as typeof fetch);
  const session = createSession(chrome.api, {
    helper,
    fetchImpl,
    now: options.now ?? (() => clock),
  });
  sessions.push(session);
  return { chrome, helper, session, sessionStore, panelFetch };
}

async function boot(session: Session): Promise<void> {
  await session.ready;
  await session.whenIdle();
}

async function clickTab(chrome: FakeChrome, session: Session, tabId: number): Promise<void> {
  await chrome.session.set({ click: { at: clock, tabId, windowId: chrome.tabsMap.get(tabId)?.windowId ?? 1 } });
  await session.whenIdle();
}

async function tick(session: Session, ms = 250): Promise<void> {
  await vi.advanceTimersByTimeAsync(ms);
  await settle();
  await session.whenIdle();
}

function savedView(state: PanelState) {
  if (state.view.kind !== "saved") throw new Error(`expected saved, got ${state.view.kind}`);
  return state.view;
}

function foundView(state: PanelState) {
  if (state.view.kind !== "found") throw new Error(`expected found, got ${state.view.kind}`);
  return state.view;
}

describe("session: looking and browsing", () => {
  it("browses page after page without saving; only click saves", async () => {
    const { chrome, helper, session, panelFetch } = makeEnv();
    const firstUrl = "https://arxiv.org/abs/1706.03762";
    panelFetch.set("https://arxiv.org/pdf/1706.03762", { status: 200, type: "application/pdf", bytes: pdfBytes(100) });
    (chrome.tabsMap.get(1) as FakeTab).page = pageData(firstUrl, {
      title: "Attention Is All You Need",
      pdf: "https://arxiv.org/pdf/1706.03762",
    });
    await boot(session);
    expect(session.state.view.kind).toBe("found");
    expect(helper.saves).toHaveLength(0);

    const seen: PanelState[] = [];
    session.subscribe((state) => seen.push(state));
    await chrome.session.set({ click: { at: clock, tabId: 1, windowId: 1 } });
    await session.whenIdle();

    const view = savedView(session.state);
    expect(view.item.outcome).toBe("added");
    expect(view.item.pdf).toBe("ok");
    expect(helper.saves).toHaveLength(1);
    const request = helper.saves[0]?.request as SaveRequest;
    expect(isUlid(request.item)).toBe(true);
    expect(request.page?.title).toBe("Attention Is All You Need");
    expect(request.project).toBe("p1");
    expect(request.pdf?.bytes).toBe(100);
    expect(helper.saves[0]?.pdfBytes?.length).toBe(100);
    expect(seen.some((state) => state.view.kind === "saving")).toBe(true);
    expect(session.state.app).toBe("running");

    const secondUrl = "https://aclanthology.org/N19-1423/";
    await chrome.updateTab(
      1,
      {
        url: secondUrl,
        title: "BERT",
        page: pageData(secondUrl, { title: "BERT", authors: ["Devlin, Jacob"], year: 2019, doi: "10.18653/v1/N19-1423", arxiv: null, pdf: null }),
      },
      { status: "complete", url: secondUrl },
    );
    await tick(session);
    expect(session.state.view.kind).toBe("found");
    expect(foundView(session.state).paper.title).toBe("BERT");
    expect(helper.saves).toHaveLength(1);
  });

  it("icon click at startup (fresh click in storage.session) saves the tab", async () => {
    const store = new FakeStorage({ click: { at: clock, tabId: 1, windowId: 1 } });
    const { helper, session } = makeEnv({ sessionStore: store });
    await boot(session);
    expect(savedView(session.state).item.outcome).toBe("added");
    expect(helper.saves).toHaveLength(1);
    expect(helper.saves[0]?.request.page?.title).toBe("Attention Is All You Need");
    expect(store.map.get("click")).toBeNull();
  });

  it("save button saves the found paper; browsing never does", async () => {
    const { helper, session } = makeEnv();
    await boot(session);
    expect(session.state.view.kind).toBe("found");
    expect(helper.saves).toHaveLength(0);
    session.save();
    await session.whenIdle();
    const view = savedView(session.state);
    expect(view.item.outcome).toBe("added");
    expect(helper.saves).toHaveLength(1);
    expect(helper.saves[0]?.request.page?.url).toBe("https://arxiv.org/abs/1706.03762");
    expect(helper.saves[0]?.request.pdf).toBeNull();
  });

  it("shows loading while a tab loads, reads on complete, and reads once more when data comes late", async () => {
    const tab: FakeTab = { id: 1, windowId: 1, active: true, url: "https://ieeexplore.ieee.org/document/8466590", title: "IEEE", status: "loading" };
    const { chrome, helper, session } = makeEnv({ tabs: [tab] });
    await boot(session);
    expect(session.state.view.kind).toBe("loading");

    const page = pageData(tab.url as string, { title: "IEEE paper", authors: ["Garcia, Luis"], year: 2018, doi: "10.1109/TPAMI.2018.2850000", arxiv: null, pdf: null });
    await chrome.updateTab(1, { status: "complete", page, title: "IEEE paper" }, { status: "complete" });
    await tick(session);
    expect(foundView(session.state).paper.title).toBe("IEEE paper");
    expect(helper.saves).toHaveLength(0);

    // Late data: complete page initially has no data, then IEEE adds it.
    const lateTab: FakeTab = { id: 2, windowId: 1, active: true, url: "https://late.example.org/paper", title: "Late", status: "complete", page: undefined };
    const late = makeEnv({ tabs: [lateTab] });
    await boot(late.session);
    expect(late.session.state.view.kind).toBe("none");
    late.chrome.tabsMap.get(2)!.page = pageData(lateTab.url as string, { title: "Late paper" });
    await vi.advanceTimersByTimeAsync(950);
    await settle();
    await late.session.whenIdle();
    expect(foundView(late.session.state).paper.title).toBe("Late paper");
    expect(late.helper.saves).toHaveLength(0);
  });

  it("reads again after complete and follows a single-page address change without a load", async () => {
    const { chrome, helper, session } = makeEnv();
    await boot(session);
    expect(foundView(session.state).paper.title).toBe("Attention Is All You Need");

    // Same complete tab: data updated (tags added later) and a complete event.
    (chrome.tabsMap.get(1) as FakeTab).page = pageData("https://arxiv.org/abs/1706.03762", {
      title: "Attention Is All You Need",
      pdf: "https://arxiv.org/pdf/1706.03762",
    });
    await chrome.updateTab(1, {}, { status: "complete" });
    await tick(session);
    expect(foundView(session.state).paper.pdf).toBe("linked");

    // SPA address change: URL changes without a page load.
    const spaUrl = "https://example.org/reader/paper-2";
    await chrome.updateTab(
      1,
      { url: spaUrl, title: "SPA paper 2", page: pageData(spaUrl, { title: "SPA paper 2" }) },
      { url: spaUrl },
    );
    await tick(session);
    expect(foundView(session.state).paper.title).toBe("SPA paper 2");
    expect(helper.saves).toHaveLength(0);
  });

  it("treats citation_* tags as a paper but JSON-LD news with no identifiers as no paper", async () => {
    const tagged = makeEnv({
      tabs: [
        articleTab(1, "https://example.org/tagged", { title: "Tagged paper", authors: [], year: null, doi: null, arxiv: null, pdf: null, citation: true }, true),
      ],
    });
    await boot(tagged.session);
    expect(foundView(tagged.session.state).paper.title).toBe("Tagged paper");

    const news = makeEnv({
      tabs: [
        articleTab(1, "https://news.example.org/story", { title: "Campus news", authors: [], year: 2024, doi: null, arxiv: null, pdf: null, citation: false }, true),
      ],
    });
    await boot(news.session);
    expect(news.session.state.view.kind).toBe("none");
  });

  it("failed PDF fetch still saves the page entry, sets fieldError, and clears it with the next action", async () => {
    const url = "https://example.org/nopdf";
    const tab = articleTab(1, url, { title: "No PDF paper", pdf: "https://example.org/missing.pdf" }, true);
    const { helper, session } = makeEnv({ tabs: [tab] });
    await boot(session);
    expect(foundView(session.state).paper.pdf).toBe("linked");
    session.save();
    await session.whenIdle();
    const view = savedView(session.state);
    expect(view.item.pdf).toBe("missing");
    expect(helper.saves).toHaveLength(1);
    expect(helper.saves[0]?.request.page?.title).toBe("No PDF paper");
    expect(helper.saves[0]?.request.pdf).toBeNull();
    expect(session.state.fieldError).toContain("could not be");
    session.dropFile(fakeFile("notes.pdf", new TextEncoder().encode("not a pdf")));
    await session.whenIdle();
    expect(session.state.fieldError).toBe("This is not a PDF.");
    session.paste("10.1000/clear");
    await session.whenIdle();
    expect(session.state.fieldError).toBeNull();
    expect(helper.saves).toHaveLength(2);
  });
});

describe("session: joining opened PDFs", () => {
  it("a PDF in the same tab joins a saved paper and adds the PDF by itself", async () => {
    const url = "https://www.mdpi.com/2078-2489/11/2/108";
    const tab = articleTab(1, url, { title: "Fastai", authors: ["Howard, Jeremy"], doi: "10.3390/info11020108", pdf: null }, true);
    const { chrome, helper, session } = makeEnv({ tabs: [tab] });
    await boot(session);
    session.save();
    await session.whenIdle();
    const before = savedView(session.state);
    expect(before.item.pdf).toBe("missing");
    const itemId = before.item.item;
    expect(helper.saves).toHaveLength(1);

    const pdfUrl = "https://www.mdpi.com/2078-2489/11/2/108/pdf";
    chrome.pdfResponses.set(pdfUrl, { status: 200, type: "application/pdf", bytes: pdfBytes(70) });
    await chrome.updateTab(
      1,
      { url: pdfUrl, title: "Fastai PDF", page: undefined },
      { url: pdfUrl, status: "complete" },
    );
    await tick(session);

    const view = savedView(session.state);
    expect(view.paper.joined).toBe(true);
    expect(view.paper.pdf).toBe("open");
    expect(view.item.item).toBe(itemId);
    expect(view.item.pdf).toBe("ok");
    expect(view.item.outcome).toBe("pdf-added");
    expect(helper.saves).toHaveLength(2);
    const second = helper.saves[1] as { request: SaveRequest; pdfBytes: Uint8Array | null };
    expect(second.request.item).toBe(itemId);
    expect(second.request.page).toBeNull();
    expect(second.request.pdf?.bytes).toBe(70);
    expect(second.pdfBytes?.length).toBe(70);
  });

  it("a PDF opened in a new tab joins through openerTabId and adds the PDF", async () => {
    const url = "https://example.org/article";
    const tab = articleTab(1, url, { title: "NeurIPS paper", authors: ["A. Author"], doi: null, arxiv: null, pdf: null }, true);
    const { chrome, helper, session } = makeEnv({ tabs: [tab] });
    await boot(session);
    session.save();
    await session.whenIdle();
    const itemId = savedView(session.state).item.item;
    expect(helper.saves).toHaveLength(1);

    const pdfUrl = "https://example.org/files/whatever.pdf";
    chrome.pdfResponses.set(pdfUrl, { status: 200, type: "application/pdf", bytes: pdfBytes(55) });
    chrome.addTab({ id: 2, windowId: 1, active: false, url: pdfUrl, title: "PDF", openerTabId: 1, page: undefined });
    await chrome.activate(2);
    await tick(session);

    const view = savedView(session.state);
    expect(view.paper.joined).toBe(true);
    expect(view.item.item).toBe(itemId);
    expect(view.item.pdf).toBe("ok");
    expect(view.item.outcome).toBe("pdf-added");
    expect(helper.saves).toHaveLength(2);
    expect(helper.saves[1]?.request.item).toBe(itemId);
    expect(helper.saves[1]?.request.pdf?.bytes).toBe(55);
  });

  it("a joined PDF on an unsaved paper only shows until save is triggered", async () => {
    const url = "https://example.org/article";
    const tab = articleTab(1, url, { title: "Unsaved paper", authors: ["A. Author"], doi: null, arxiv: null, pdf: null }, true);
    const { chrome, helper, session } = makeEnv({ tabs: [tab] });
    await boot(session);
    expect(session.state.view.kind).toBe("found");

    const pdfUrl = "https://example.org/files/paper.pdf";
    chrome.pdfResponses.set(pdfUrl, { status: 200, type: "application/pdf", bytes: pdfBytes(60) });
    chrome.addTab({ id: 2, windowId: 1, active: false, url: pdfUrl, title: "PDF", openerTabId: 1, page: undefined });
    await chrome.activate(2);
    await tick(session);

    const shown = foundView(session.state);
    expect(shown.paper.joined).toBe(true);
    expect(shown.paper.pdf).toBe("open");
    expect(shown.paper.title).toBe("Unsaved paper");
    expect(helper.saves).toHaveLength(0);

    await clickTab(chrome, session, 2);
    const view = savedView(session.state);
    expect(helper.saves).toHaveLength(1);
    const request = helper.saves[0]?.request as SaveRequest;
    expect(isUlid(request.item)).toBe(true);
    expect(request.page?.title).toBe("Unsaved paper");
    expect(request.pdf?.bytes).toBe(60);
    expect(helper.saves[0]?.pdfBytes?.length).toBe(60);
    expect(view.paper.joined).toBe(true);
    expect(view.item.pdf).toBe("ok");
  });

  it("joins a PDF tab even while the PDF is still loading", async () => {
    const url = "https://example.org/article";
    const tab = articleTab(1, url, { title: "Loading PDF paper", authors: ["A. Author"], doi: null, arxiv: null, pdf: null }, true);
    const { chrome, helper, session } = makeEnv({ tabs: [tab] });
    await boot(session);
    session.save();
    await session.whenIdle();
    const itemId = savedView(session.state).item.item;

    const pdfUrl = "https://example.org/files/loading.pdf";
    chrome.pdfResponses.set(pdfUrl, { status: 200, type: "application/pdf", bytes: pdfBytes(33) });
    chrome.addTab({ id: 2, windowId: 1, active: false, url: pdfUrl, title: "Loading PDF", status: "loading", openerTabId: 1, page: undefined });
    await chrome.activate(2);
    await tick(session);
    const view = savedView(session.state);
    expect(view.paper.joined).toBe(true);
    expect(view.item.item).toBe(itemId);
    expect(view.item.pdf).toBe("ok");
    expect(helper.saves).toHaveLength(2);
  });

  it("joins by the page's own PDF link in a new tab without opener", async () => {
    const url = "https://proceedings.example.org/abstract";
    const pdfUrl = "https://proceedings.example.org/files/paper-123.pdf";
    const tab = articleTab(1, url, { title: "Proceedings paper", authors: ["A. Author"], doi: null, arxiv: null, pdf: null }, true);
    const { chrome, helper, session } = makeEnv({ tabs: [tab] });
    await boot(session);
    // Save the entry only, then let the page's own PDF link match the new PDF tab.
    session.save();
    await session.whenIdle();
    expect(savedView(session.state).item.pdf).toBe("missing");
    const itemId = savedView(session.state).item.item;
    chrome.pdfResponses.set(pdfUrl, { status: 200, type: "application/pdf", bytes: pdfBytes(45) });
    // Same article page gains its PDF link on a complete re-read.
    const linked = pageData(url, { title: "Proceedings paper", authors: ["A. Author"], doi: null, arxiv: null, pdf: pdfUrl });
    await chrome.updateTab(1, { page: linked }, { status: "complete" });
    await tick(session);
    // Now open the linked PDF in a new tab (no opener, but the URL matches page.pdf).
    chrome.addTab({ id: 2, windowId: 1, active: false, url: pdfUrl, title: "PDF", page: undefined });
    await chrome.activate(2);
    await tick(session);
    const view = savedView(session.state);
    expect(view.paper.joined).toBe(true);
    expect(view.item.item).toBe(itemId);
    expect(view.item.pdf).toBe("ok");
    expect(view.item.outcome).toBe("pdf-added");
    expect(helper.saves).toHaveLength(2);
  });
});

describe("session: concurrency, page change, closed tabs, helper gone", () => {
  it("two saves at once keep their own state", async () => {
    const urlA = "https://example.org/a";
    const urlB = "https://example.org/b";
    const tabA = articleTab(1, urlA, { title: "Paper A", doi: null, arxiv: null, pdf: null }, true);
    const tabB = articleTab(2, urlB, { title: "Paper B", doi: null, arxiv: null, pdf: null }, false);
    const { chrome, helper, session } = makeEnv({ tabs: [tabA, tabB] });
    await boot(session);

    const gates = new Map<string, { gate: ReturnType<typeof deferred<ItemState>>; final: ItemState }>();
    helper.saveHandler = async (request, pdf, onItem, h) => {
      const title = request.page?.title ?? "x";
      const existing = h.items.get(request.item);
      onItem?.(makeItem(request, pdf, existing, h.helloInfo.projects, "working"));
      const gate = deferred<ItemState>();
      const final = makeItem(request, pdf, existing, h.helloInfo.projects, "done");
      gates.set(title, { gate, final });
      const result = await gate.promise;
      h.items.set(request.item, result);
      return result;
    };

    await chrome.session.set({ click: { at: clock, tabId: 1, windowId: 1 } });
    await settle();
    expect(helper.saves).toHaveLength(1);
    expect(session.state.view.kind).toBe("saving");
    if (session.state.view.kind === "saving") expect(session.state.view.paper.title).toBe("Paper A");

    await chrome.activate(2);
    await vi.advanceTimersByTimeAsync(200);
    await settle();
    expect(session.state.view.kind).toBe("found");
    expect(foundView(session.state).paper.title).toBe("Paper B");

    session.save();
    await settle();
    expect(helper.saves).toHaveLength(2);
    expect(session.state.view.kind).toBe("saving");
    if (session.state.view.kind === "saving") expect(session.state.view.paper.title).toBe("Paper B");

    gates.get("Paper B")?.gate.resolve(gates.get("Paper B")?.final as ItemState);
    await settle();
    expect(session.state.view.kind).toBe("saved");
    expect(savedView(session.state).paper.title).toBe("Paper B");
    const itemB = savedView(session.state).item.item;
    expect(isUlid(itemB)).toBe(true);

    await chrome.activate(1);
    await vi.advanceTimersByTimeAsync(200);
    await settle();
    expect(session.state.view.kind).toBe("saving");
    if (session.state.view.kind === "saving") expect(session.state.view.paper.title).toBe("Paper A");

    gates.get("Paper A")?.gate.resolve(gates.get("Paper A")?.final as ItemState);
    await settle();
    await session.whenIdle();
    expect(session.state.view.kind).toBe("saved");
    const viewA = savedView(session.state);
    expect(viewA.paper.title).toBe("Paper A");
    expect(viewA.item.item).not.toBe(itemB);
    expect(helper.saves).toHaveLength(2);

    await chrome.activate(2);
    await vi.advanceTimersByTimeAsync(200);
    await settle();
    await session.whenIdle();
    expect(savedView(session.state).item.item).toBe(itemB);
  });

  it("page change during a save does not steal or lose the paper state", async () => {
    const urlA = "https://example.org/a";
    const urlB = "https://example.org/b";
    const tab = articleTab(1, urlA, { title: "Paper A", doi: null, arxiv: null, pdf: null }, true);
    const { chrome, helper, session } = makeEnv({ tabs: [tab] });
    await boot(session);
    const gate = deferred<void>();
    let finalA: ItemState | null = null;
    helper.saveHandler = async (request, pdf, onItem, h) => {
      const existing = h.items.get(request.item);
      onItem?.(makeItem(request, pdf, existing, h.helloInfo.projects, "working"));
      finalA = makeItem(request, pdf, existing, h.helloInfo.projects, "done");
      await gate.promise;
      h.items.set(request.item, finalA);
      return finalA;
    };

    await chrome.session.set({ click: { at: clock, tabId: 1, windowId: 1 } });
    await settle();
    expect(session.state.view.kind).toBe("saving");
    const itemA = (finalA as ItemState | null)?.item;
    expect(isUlid(itemA as string)).toBe(true);

    await chrome.updateTab(
      1,
      { url: urlB, title: "Paper B", page: pageData(urlB, { title: "Paper B" }) },
      { url: urlB, status: "complete" },
    );
    await vi.advanceTimersByTimeAsync(200);
    await settle();
    expect(session.state.view.kind).toBe("found");
    expect(foundView(session.state).paper.title).toBe("Paper B");

    gate.resolve();
    await settle();
    expect(session.state.view.kind).toBe("found");
    expect(foundView(session.state).paper.title).toBe("Paper B");
    expect(helper.saves).toHaveLength(1);

    await chrome.updateTab(
      1,
      { url: urlA, title: "Paper A", page: pageData(urlA, { title: "Paper A", doi: null, arxiv: null, pdf: null }) },
      { url: urlA, status: "complete" },
    );
    await tick(session);
    const view = savedView(session.state);
    expect(view.paper.title).toBe("Paper A");
    expect(view.item.item).toBe(itemA);
  });

  it("a tab closed during a save keeps the paper state; coming back shows it", async () => {
    const urlA = "https://example.org/a";
    const tab = articleTab(1, urlA, { title: "Paper A", doi: null, arxiv: null, pdf: null }, true);
    const { chrome, helper, session } = makeEnv({ tabs: [tab] });
    await boot(session);
    const gate = deferred<void>();
    let finalA: ItemState | null = null;
    helper.saveHandler = async (request, pdf, onItem, h) => {
      const existing = h.items.get(request.item);
      onItem?.(makeItem(request, pdf, existing, h.helloInfo.projects, "working"));
      finalA = makeItem(request, pdf, existing, h.helloInfo.projects, "done");
      await gate.promise;
      h.items.set(request.item, finalA);
      return finalA;
    };
    await chrome.session.set({ click: { at: clock, tabId: 1, windowId: 1 } });
    await settle();
    const itemA = (finalA as ItemState | null)?.item as string;
    chrome.tabsMap.delete(1);
    gate.resolve();
    await settle();
    await session.whenIdle();

    chrome.addTab({ ...articleTab(3, urlA, { title: "Paper A", doi: null, arxiv: null, pdf: null }, true), active: true });
    await chrome.activate(3);
    await tick(session);
    const view = savedView(session.state);
    expect(view.item.item).toBe(itemA);
    expect(view.paper.title).toBe("Paper A");
    expect(helper.saves).toHaveLength(1);
  });

  it("helper gone during a save keeps the paper, shows failed on return, retry uses the same item", async () => {
    const url = "https://example.org/a";
    const tab = articleTab(1, url, { title: "Paper A", doi: null, arxiv: null, pdf: null }, true);
    const { chrome, helper, session } = makeEnv({ tabs: [tab] });
    await boot(session);
    helper.saveHandler = async (request, pdf, onItem, h) => {
      const existing = h.items.get(request.item);
      onItem?.(makeItem(request, pdf, existing, h.helloInfo.projects, "working"));
      throw new Error("Specified native messaging host not found.");
    };
    await chrome.session.set({ click: { at: clock, tabId: 1, windowId: 1 } });
    await settle();
    await session.whenIdle();
    const failed = session.state.view;
    expect(failed.kind).toBe("failed");
    if (failed.kind === "failed") expect(failed.message).toBe("Open Paper Writer once, then try again.");
    expect(session.state.app).toBe("not-found");
    expect(helper.saves).toHaveLength(1);
    const itemId = helper.saves[0]?.request.item as string;
    expect(isUlid(itemId)).toBe(true);

    // Coming back to the page shows the failed paper again.
    await chrome.updateTab(1, { url: "https://example.org/other", title: "Other", page: undefined }, { url: "https://example.org/other" });
    await tick(session);
    expect(session.state.view.kind).toBe("none");
    await chrome.updateTab(
      1,
      { url, title: "Paper A", page: pageData(url, { title: "Paper A", doi: null, arxiv: null, pdf: null }) },
      { url, status: "complete" },
    );
    await tick(session);
    expect(session.state.view.kind).toBe("failed");

    helper.saveHandler = null;
    session.retry();
    await session.whenIdle();
    const view = savedView(session.state);
    expect(view.item.item).toBe(itemId);
    expect(helper.saves).toHaveLength(2);
    expect(helper.saves[1]?.request.item).toBe(itemId);
    expect(helper.saves[1]?.request.page?.title).toBe("Paper A");
    expect(session.state.app).toBe("running");
  });
});

describe("session: drop, paste, undo, move, show, app states", () => {
  it("rejects non-PDF and too-large drops, then saves a dropped PDF alone", async () => {
    const { chrome, helper, session } = makeEnv({ tabs: [emptyTab(1, "https://example.org/empty", true)] });
    await boot(session);
    expect(session.state.view.kind).toBe("none");

    session.dropFile(fakeFile("notes.pdf", new TextEncoder().encode("hello")));
    await session.whenIdle();
    expect(session.state.fieldError).toBe("This is not a PDF.");
    expect(helper.saves).toHaveLength(0);

    const big = {
      name: "big.pdf",
      size: MAX_PDF_BYTES + 1,
      arrayBuffer: async () => new ArrayBuffer(0),
    } as unknown as File;
    session.dropFile(big);
    await session.whenIdle();
    expect(session.state.fieldError).toBe("This PDF is too big.");
    expect(helper.saves).toHaveLength(0);

    const bytes = pdfBytes(40);
    session.dropFile(fakeFile("dropped.pdf", bytes));
    await session.whenIdle();
    const view = savedView(session.state);
    expect(view.paper.pdf).toBe("dropped");
    expect(view.paper.hasEntry).toBe(false);
    expect(view.item.pdf).toBe("ok");
    expect(helper.saves).toHaveLength(1);
    const request = helper.saves[0]?.request as SaveRequest;
    expect(isUlid(request.item)).toBe(true);
    expect(request.page).toBeNull();
    expect(request.pasted).toBeNull();
    expect(request.pdf).toEqual({ file_name: "dropped.pdf", source_url: null, bytes: 40 });
    expect(helper.saves[0]?.pdfBytes).toEqual(bytes);
    expect(session.state.fieldError).toBeNull();
    expect(chrome.session.map.get("article")).toBeNull();
  });

  it("dropping a PDF on a found page saves page and PDF as one paper", async () => {
    const { helper, session } = makeEnv();
    await boot(session);
    session.dropFile(fakeFile("paper.pdf", pdfBytes(30)));
    await session.whenIdle();
    const view = savedView(session.state);
    expect(view.paper.pdf).toBe("dropped");
    expect(helper.saves).toHaveLength(1);
    const request = helper.saves[0]?.request as SaveRequest;
    expect(request.page?.title).toBe("Attention Is All You Need");
    expect(request.pdf?.bytes).toBe(30);
    expect(view.item.entry).toBe("ok");
    expect(view.item.pdf).toBe("ok");
  });

  it("pastes BibTeX as it is, alone or added to the same saved item in order", async () => {
    const { helper, session } = makeEnv({ tabs: [emptyTab(1, "https://example.org/empty", true)] });
    await boot(session);
    session.paste("   ");
    await session.whenIdle();
    expect(helper.saves).toHaveLength(0);

    session.paste("  @article{x, title={X}}  ");
    await session.whenIdle();
    const view = savedView(session.state);
    expect(view.item.outcome).toBe("added");
    expect(helper.saves).toHaveLength(1);
    const first = helper.saves[0]?.request as SaveRequest;
    expect(first.page).toBeNull();
    expect(first.pasted).toBe("@article{x, title={X}}");
    expect(first.pdf).toBeNull();

    session.paste("10.1000/second");
    await session.whenIdle();
    expect(helper.saves).toHaveLength(2);
    const second = helper.saves[1]?.request as SaveRequest;
    expect(second.item).toBe(first.item);
    expect(second.page).toBeNull();
    expect(second.pasted).toBe("10.1000/second");
    expect(second.pdf).toBeNull();
    expect(savedView(session.state).item.item).toBe(first.item);
  });

  it("pasting on a found page sends page and pasted together", async () => {
    const { helper, session } = makeEnv();
    await boot(session);
    session.paste("@misc{key, title={Pasted}}");
    await session.whenIdle();
    expect(helper.saves).toHaveLength(1);
    const request = helper.saves[0]?.request as SaveRequest;
    expect(request.page?.title).toBe("Attention Is All You Need");
    expect(request.pasted).toBe("@misc{key, title={Pasted}}");
  });

  it("pasting later adds an entry to a saved paper missing its entry on the same item", async () => {
    const url = "https://example.org/pdf-only";
    const pdfUrl = "https://example.org/paper.pdf";
    const tab = articleTab(1, url, { title: "PDF only page", authors: [], year: null, doi: null, arxiv: null, pdf: pdfUrl }, true);
    const panelFetch = new Map<string, PanelPdf>([[pdfUrl, { status: 200, type: "application/pdf", bytes: pdfBytes(25) }]]);
    const { helper, session } = makeEnv({ tabs: [tab], panelFetch });
    await boot(session);
    expect(foundView(session.state).paper.hasEntry).toBe(false);
    helper.saveHandler = async (request, pdf, onItem, h) => {
      const existing = h.items.get(request.item);
      onItem?.(makeItem(request, pdf, existing, h.helloInfo.projects, "working"));
      const final: ItemState = {
        ...makeItem(request, pdf, existing, h.helloInfo.projects, "done"),
        entry: "missing",
      };
      onItem?.(final);
      h.items.set(request.item, final);
      return final;
    };
    session.save();
    await session.whenIdle();
    const before = savedView(session.state);
    expect(before.item.entry).toBe("missing");
    expect(before.item.pdf).toBe("ok");
    const itemId = before.item.item;

    helper.saveHandler = null;
    session.paste("@article{x, title={Fixed}}");
    await session.whenIdle();
    const view = savedView(session.state);
    expect(view.item.item).toBe(itemId);
    expect(view.item.entry).toBe("ok");
    expect(helper.saves).toHaveLength(2);
    const second = helper.saves[1]?.request as SaveRequest;
    expect(second.item).toBe(itemId);
    expect(second.page).toBeNull();
    expect(second.pasted).toBe("@article{x, title={Fixed}}");
    expect(second.pdf).toBeNull();
  });

  it("choosing a project before saving sets where the next paper goes", async () => {
    const { helper, session } = makeEnv();
    await boot(session);
    session.chooseProject("p2");
    expect(session.state.project).toBe("p2");
    session.save();
    await session.whenIdle();
    expect(helper.saves[0]?.request.project).toBe("p2");
    expect(savedView(session.state).item.project?.id).toBe("p2");
  });

  it("undo removes and Save again makes a new ULID item; choosing a project on a saved paper moves it", async () => {
    const { helper, session } = makeEnv();
    await boot(session);
    session.save();
    await session.whenIdle();
    const first = savedView(session.state).item;
    expect(first.project?.id).toBe("p1");

    session.chooseProject("p2");
    await session.whenIdle();
    expect(helper.moveCalls).toEqual([{ item: first.item, project: "p2" }]);
    expect(savedView(session.state).item.project?.id).toBe("p2");
    expect(session.state.project).toBe("p1");

    session.undo();
    await session.whenIdle();
    expect(helper.undoCalls).toEqual([first.item]);
    expect(savedView(session.state).item.outcome).toBe("undone");

    session.save();
    await session.whenIdle();
    const view = savedView(session.state);
    expect(view.item.item).not.toBe(first.item);
    expect(isUlid(view.item.item)).toBe(true);
    expect(view.item.outcome).toBe("added");
    expect(helper.saves).toHaveLength(2);
    expect(helper.saves[1]?.request.item).toBe(view.item.item);
  });

  it("show sends the saved item, or null when there is no saved paper", async () => {
    const { helper, session } = makeEnv({ tabs: [emptyTab(1, "https://example.org/empty", true)] });
    await boot(session);
    session.show();
    await session.whenIdle();
    expect(helper.showCalls).toEqual([null]);

    const env = makeEnv();
    await boot(env.session);
    env.session.show();
    await env.session.whenIdle();
    expect(env.helper.showCalls).toEqual([null]);
    env.session.save();
    await env.session.whenIdle();
    const itemId = savedView(env.session.state).item.item;
    env.session.show();
    await env.session.whenIdle();
    expect(env.helper.showCalls).toEqual([null, itemId]);
  });

  it("app closed still saves and the item waits; wrong version fails clearly; missing helper shows not-found", async () => {
    const closedHelper = new FakeHelper();
    closedHelper.helloInfo.app_running = false;
    closedHelper.saveHandler = async (request, pdf, onItem, h) => {
      const existing = h.items.get(request.item);
      const final = { ...makeItem(request, pdf, existing, h.helloInfo.projects, "waiting"), outcome: "added" as const };
      onItem?.(final);
      h.items.set(request.item, final);
      return final;
    };
    const closed = makeEnv({ helper: closedHelper });
    await boot(closed.session);
    expect(closed.session.state.app).toBe("closed");
    closed.session.save();
    await closed.session.whenIdle();
    const waiting = savedView(closed.session.state);
    expect(waiting.item.phase).toBe("waiting");
    expect(waiting.item.outcome).toBe("added");
    expect(closed.helper.saves).toHaveLength(1);

    const wrongHelper = new FakeHelper();
    wrongHelper.helloInfo.protocol = 2;
    const wrong = makeEnv({ helper: wrongHelper });
    await boot(wrong.session);
    expect(wrong.session.state.app).toBe("wrong-version");
    wrong.session.save();
    await wrong.session.whenIdle();
    expect(wrong.session.state.view.kind).toBe("failed");
    if (wrong.session.state.view.kind === "failed") {
      expect(wrong.session.state.view.message).toContain("Restart your browser");
    }
    expect(wrongHelper.saves).toHaveLength(0);

    const missingHelper = new FakeHelper();
    missingHelper.helloError = new Error("Specified native messaging host not found.");
    const missing = makeEnv({ helper: missingHelper });
    await boot(missing.session);
    expect(missing.session.state.app).toBe("not-found");
    expect(missing.session.state.view.kind).toBe("found");
    expect(missingHelper.saves).toHaveLength(0);
  });

  it("a PDF-only tab that cannot be read fails with a clear message", async () => {
    const pdfUrl = "https://example.org/files/paper.pdf";
    const tab: FakeTab = { id: 1, windowId: 1, active: true, url: pdfUrl, title: "paper.pdf", status: "complete", page: undefined };
    const { helper, session } = makeEnv({ tabs: [tab] });
    await boot(session);
    expect(foundView(session.state).paper.pdf).toBe("open");
    session.save();
    await session.whenIdle();
    expect(helper.saves).toHaveLength(0);
    expect(session.state.view.kind).toBe("failed");
    if (session.state.view.kind === "failed") {
      expect(session.state.view.message).toContain("could not");
    }
    expect(session.state.fieldError).toContain("could not");
  });
});

describe("session: closed panel and restored state", () => {
  it("the last paper survives a closed panel and its PDF joins in a new tab", async () => {
    const url = "https://example.org/paper";
    const pageSpec: PageSpec = { title: "Saved article", authors: ["A. Author"], year: 2020, doi: null, arxiv: null, pdf: null };
    const first = makeEnv({ tabs: [articleTab(1, url, pageSpec, true)] });
    await boot(first.session);
    first.session.save();
    await first.session.whenIdle();
    const itemId = savedView(first.session.state).item.item;
    expect(savedView(first.session.state).item.pdf).toBe("missing");
    const stored = Object.fromEntries(first.sessionStore.snapshot());
    first.session.dispose();

    const store2 = new FakeStorage(stored);
    const pdfUrl = "https://example.org/files/paper.pdf";
    const chrome2 = new FakeChrome({
      session: store2,
      tabs: [
        { id: 1, windowId: 1, active: false, url, title: "Saved article", status: "complete", page: pageData(url, pageSpec) },
        { id: 2, windowId: 1, active: true, url: pdfUrl, title: "PDF", status: "complete", openerTabId: 1, page: undefined },
      ],
    });
    chrome2.pdfResponses.set(pdfUrl, { status: 200, type: "application/pdf", bytes: pdfBytes(50) });
    const helper2 = new FakeHelper();
    const fetchImpl = (async () => {
      throw new Error("no panel fetch needed");
    }) as unknown as typeof fetch;
    const session2 = createSession(chrome2.api, { helper: helper2, fetchImpl, now: () => clock });
    sessions.push(session2);
    await boot(session2);
    const view = savedView(session2.state);
    expect(view.paper.joined).toBe(true);
    expect(view.item.item).toBe(itemId);
    expect(view.item.pdf).toBe("ok");
    expect(helper2.saves).toHaveLength(1);
    const request = helper2.saves[0]?.request as SaveRequest;
    expect(request.item).toBe(itemId);
    expect(request.page).toBeNull();
    expect(request.pdf?.bytes).toBe(50);
  });

  it("reopening on the article page shows the saved paper, and waiting papers refresh with status", async () => {
    const url = "https://example.org/paper";
    const pageSpec: PageSpec = { title: "Saved article", authors: ["A. Author"], year: 2020, doi: null, arxiv: null, pdf: null };
    const first = makeEnv({ tabs: [articleTab(1, url, pageSpec, true)] });
    await boot(first.session);
    first.session.save();
    await first.session.whenIdle();
    const itemId = savedView(first.session.state).item.item;
    const stored = Object.fromEntries(first.sessionStore.snapshot());
    first.session.dispose();

    const chrome2 = new FakeChrome({
      session: new FakeStorage(stored),
      tabs: [articleTab(1, url, pageSpec, true)],
    });
    const helper2 = new FakeHelper();
    const fetchImpl = (async () => {
      throw new Error("no fetch");
    }) as unknown as typeof fetch;
    const session2 = createSession(chrome2.api, { helper: helper2, fetchImpl, now: () => clock });
    sessions.push(session2);
    await boot(session2);
    const view = savedView(session2.state);
    expect(view.item.item).toBe(itemId);
    expect(helper2.saves).toHaveLength(0);

    // Waiting state persisted, then status reports the app finished the import.
    const waitingHelper = new FakeHelper();
    waitingHelper.helloInfo.app_running = false;
    waitingHelper.saveHandler = async (request, pdf, onItem, h) => {
      const existing = h.items.get(request.item);
      const final = { ...makeItem(request, pdf, existing, h.helloInfo.projects, "waiting"), outcome: "added" as const };
      onItem?.(final);
      h.items.set(request.item, final);
      return final;
    };
    const waiting = makeEnv({ helper: waitingHelper, tabs: [articleTab(5, url, pageSpec, true)] });
    await boot(waiting.session);
    waiting.session.save();
    await waiting.session.whenIdle();
    const waitingItem = savedView(waiting.session.state).item;
    expect(waitingItem.phase).toBe("waiting");
    const storedWaiting = Object.fromEntries(waiting.sessionStore.snapshot());
    waiting.session.dispose();

    const chrome3 = new FakeChrome({
      session: new FakeStorage(storedWaiting),
      tabs: [articleTab(5, url, pageSpec, true)],
    });
    const helper3 = new FakeHelper();
    helper3.statusHandler = async (item) => ({
      ...waitingItem,
      item,
      phase: "done",
      outcome: "added",
      pdf: "missing",
    });
    const session3 = createSession(chrome3.api, {
      helper: helper3,
      fetchImpl,
      now: () => clock,
    });
    sessions.push(session3);
    await boot(session3);
    const refreshed = savedView(session3.state);
    expect(refreshed.item.phase).toBe("done");
    expect(refreshed.item.item).toBe(waitingItem.item);
    expect(helper3.statusCalls).toContain(waitingItem.item);
    expect(helper3.saves).toHaveLength(0);
  });
});

describe("session: saving view and PDF progress", () => {
  it("shows saving at once and publishes streamed panel PDF progress at most 5 times a second", async () => {
    const pdfUrl = "https://example.org/paper.pdf";
    const total = 400;
    let t = 1_000_000;
    const queue: Array<Uint8Array | null> = [];
    let waiter: ((value: Uint8Array | null) => void) | null = null;
    const pushChunk = (chunk: Uint8Array | null): void => {
      if (waiter) {
        const resolve = waiter;
        waiter = null;
        resolve(chunk);
      } else {
        queue.push(chunk);
      }
    };
    const body = {
      getReader: () => ({
        read: async () => {
          let next: Uint8Array | null;
          if (queue.length > 0) next = queue.shift() ?? null;
          else next = await new Promise<Uint8Array | null>((resolve) => (waiter = resolve));
          return next === null ? { done: true, value: undefined } : { done: false, value: next };
        },
        cancel: async () => {},
      }),
    };
    const fetchImpl = (async () => ({
      status: 200,
      headers: {
        get: (name: string) => {
          const key = name.toLowerCase();
          if (key === "content-length") return String(total);
          if (key === "content-type") return "application/pdf";
          return null;
        },
      },
      body,
      arrayBuffer: async () => new ArrayBuffer(0),
    })) as unknown as typeof fetch;
    const tab = articleTab(1, "https://example.org/article", { title: "Streaming paper", pdf: pdfUrl }, true);
    const { session } = makeEnv({ tabs: [tab], fetchImpl, now: () => t });
    await boot(session);

    const snapshots: Array<{ at: number; state: PanelState }> = [];
    session.subscribe((state) => snapshots.push({ at: t, state }));
    session.save();
    expect(session.state.view.kind).toBe("saving");
    await settle();
    const firstSaving = session.state.view;
    expect(firstSaving.kind).toBe("saving");
    if (firstSaving.kind === "saving") {
      expect(firstSaving.pdf_progress).toEqual({ done: 0, total });
    }

    for (let i = 0; i < 8; i++) {
      t += 100;
      await vi.advanceTimersByTimeAsync(100);
      const chunk = new Uint8Array(50).fill(65 + i);
      if (i === 0) chunk.set(new TextEncoder().encode("%PDF-1.4\n"));
      pushChunk(chunk);
      await settle();
    }
    t += 100;
    await vi.advanceTimersByTimeAsync(100);
    pushChunk(null);
    await settle();
    await session.whenIdle();
    expect(savedView(session.state).item.pdf).toBe("ok");

    const progressTimes: number[] = [];
    let lastProgress = "";
    for (const entry of snapshots) {
      if (entry.state.view.kind !== "saving" || !entry.state.view.pdf_progress) continue;
      const key = `${entry.state.view.pdf_progress.done}/${entry.state.view.pdf_progress.total}`;
      if (key === lastProgress) continue;
      lastProgress = key;
      progressTimes.push(entry.at);
    }
    expect(progressTimes.length).toBeGreaterThan(1);
    for (const start of progressTimes) {
      const inWindow = progressTimes.filter((time) => time >= start && time < start + 1000).length;
      expect(inWindow).toBeLessThanOrEqual(5);
    }
    expect(
      snapshots.some(
        (entry) =>
          entry.state.view.kind === "saving" &&
          (entry.state.view.pdf_progress?.done ?? 0) > 0 &&
          entry.state.view.pdf_progress?.total === total,
      ),
    ).toBe(true);
  });

  it("keeps pdf_progress null for the fetch inside the page", async () => {
    const pdfUrl = "https://example.org/paper.pdf";
    const tab = articleTab(1, "https://example.org/article", { title: "Page fetch paper", pdf: pdfUrl }, true);
    const htmlResponse = (async () => ({
      status: 200,
      headers: { get: (name: string) => (name.toLowerCase() === "content-type" ? "text/html" : null) },
      body: null,
      arrayBuffer: async () => new TextEncoder().encode("<html>login</html>").buffer,
    })) as unknown as typeof fetch;
    const { chrome, helper, session } = makeEnv({ tabs: [tab], fetchImpl: htmlResponse });
    chrome.pdfResponses.set(pdfUrl, { status: 200, type: "application/pdf", bytes: pdfBytes(42) });
    await boot(session);
    const snapshots: PanelState[] = [];
    session.subscribe((state) => snapshots.push(state));
    session.save();
    await session.whenIdle();
    expect(savedView(session.state).item.pdf).toBe("ok");
    expect(helper.saves).toHaveLength(1);
    for (const snapshot of snapshots) {
      if (snapshot.view.kind === "saving") expect(snapshot.view.pdf_progress).toBeNull();
    }
  });
});

describe("session: click windows, lost click, and timing", () => {
  const noFetch = (async () => {
    throw new Error("no fetch");
  }) as unknown as typeof fetch;

  it("two windows share storage but only the clicked window's panel saves and clears", async () => {
    const shared = new FakeStorage();
    const helperA = new FakeHelper();
    const helperB = new FakeHelper();
    const chromeA = new FakeChrome({
      session: shared,
      tabs: [{ ...articleTab(1, "https://example.org/a", { title: "Paper A", doi: null, arxiv: null, pdf: null }, true), windowId: 1 }],
    });
    const chromeB = new FakeChrome({
      session: shared,
      tabs: [{ ...articleTab(2, "https://example.org/b", { title: "Paper B", doi: null, arxiv: null, pdf: null }, true), windowId: 2 }],
    });
    const sessionA = createSession(chromeA.api, { helper: helperA, fetchImpl: noFetch, now: () => clock });
    const sessionB = createSession(chromeB.api, { helper: helperB, fetchImpl: noFetch, now: () => clock });
    sessions.push(sessionA, sessionB);
    await sessionA.ready;
    await sessionB.ready;
    await Promise.all([sessionA.whenIdle(), sessionB.whenIdle()]);

    await shared.set({ click: { at: clock, tabId: 1, windowId: 1 } });
    await settle();
    await sessionA.whenIdle();
    await sessionB.whenIdle();
    expect(helperA.saves).toHaveLength(1);
    expect(helperA.saves[0]?.request.page?.title).toBe("Paper A");
    expect(helperB.saves).toHaveLength(0);
    expect(shared.map.get("click")).toBeNull();

    await shared.set({ click: { at: clock, tabId: 2, windowId: 2 } });
    await settle();
    await sessionA.whenIdle();
    await sessionB.whenIdle();
    expect(helperA.saves).toHaveLength(1);
    expect(helperB.saves).toHaveLength(1);
    expect(helperB.saves[0]?.request.page?.title).toBe("Paper B");
    expect(shared.map.get("click")).toBeNull();
  });

  it("takes a click that arrives before the first storage get, and handles it once", async () => {
    const store = new FakeStorage();
    const originalGet = store.get.bind(store);
    let releaseGate!: () => void;
    const gate = new Promise<void>((resolve) => {
      releaseGate = resolve;
    });
    let first = true;
    store.get = async (keys) => {
      if (first) {
        first = false;
        await gate;
      }
      return originalGet(keys);
    };
    const helper = new FakeHelper();
    const chrome = new FakeChrome({
      session: store,
      tabs: [articleTab(1, "https://example.org/a", { title: "Paper A", doi: null, arxiv: null, pdf: null }, true)],
    });
    const session = createSession(chrome.api, { helper, fetchImpl: noFetch, now: () => clock });
    sessions.push(session);
    await settle();
    await store.set({ click: { at: clock, tabId: 1, windowId: 1 } });
    releaseGate();
    await session.ready;
    await settle();
    await session.whenIdle();
    expect(helper.saves).toHaveLength(1);
    expect(helper.saves[0]?.request.page?.title).toBe("Paper A");
    expect(store.map.get("click")).toBeNull();
  });

  it("takes a late click up to 30 seconds old, and ignores older ones", async () => {
    const freshStore = new FakeStorage({
      click: { at: clock - 29_000, tabId: 1, windowId: 1 },
    });
    const fresh = makeEnv({ sessionStore: freshStore });
    await boot(fresh.session);
    expect(fresh.helper.saves).toHaveLength(1);
    expect(freshStore.map.get("click")).toBeNull();

    const staleStore = new FakeStorage({
      click: { at: clock - 31_000, tabId: 1, windowId: 1 },
    });
    const stale = makeEnv({ sessionStore: staleStore });
    await boot(stale.session);
    expect(stale.helper.saves).toHaveLength(0);
    expect(stale.session.state.view.kind).toBe("found");
    expect(staleStore.map.get("click")).toBeNull();
  });

  it("holds a runtime panel port and disconnects it on dispose", async () => {
    const { chrome, session } = makeEnv();
    await boot(session);
    expect(chrome.connectedPorts).toHaveLength(1);
    expect(chrome.connectedPorts[0]?.name).toBe("panel");
    expect(chrome.connectedPorts[0]?.closed).toBe(false);
    session.dispose();
    expect(chrome.connectedPorts[0]?.closed).toBe(true);
  });
});

describe("session: refresh", () => {
  it("refreshes on focus and visibility, exposes new projects, and has no timer otherwise", async () => {
    const { helper, session } = makeEnv();
    await boot(session);
    expect(helper.refreshCalls).toBe(0);
    await vi.advanceTimersByTimeAsync(20_000);
    expect(helper.refreshCalls).toBe(0);

    helper.helloInfo.projects = [
      { id: "p1", title: "Adaptive Retrieval" },
      { id: "p2", title: "Thesis" },
      { id: "p3", title: "New project" },
    ];
    window.dispatchEvent(new Event("focus"));
    await settle();
    await session.whenIdle();
    expect(helper.refreshCalls).toBe(1);
    expect(session.state.projects.map((project) => project.id)).toEqual(["p1", "p2", "p3"]);

    document.dispatchEvent(new Event("visibilitychange"));
    await settle();
    await session.whenIdle();
    expect(helper.refreshCalls).toBe(2);

    session.save();
    await session.whenIdle();
    await vi.advanceTimersByTimeAsync(20_000);
    expect(helper.refreshCalls).toBe(2);
  });

  it("refreshes every 5 s while the app is not running, and stops once it runs", async () => {
    const helper = new FakeHelper();
    helper.helloInfo.app_running = false;
    const { session } = makeEnv({ helper });
    await boot(session);
    expect(session.state.app).toBe("closed");
    expect(helper.refreshCalls).toBe(0);

    await vi.advanceTimersByTimeAsync(5000);
    await settle();
    await session.whenIdle();
    expect(helper.refreshCalls).toBe(1);

    helper.helloInfo.app_running = true;
    await vi.advanceTimersByTimeAsync(5000);
    await settle();
    await session.whenIdle();
    expect(helper.refreshCalls).toBe(2);
    expect(session.state.app).toBe("running");

    await vi.advanceTimersByTimeAsync(20_000);
    await settle();
    expect(helper.refreshCalls).toBe(2);
  });

  it("refreshes every 5 s while the shown item is waiting, asks status, and then stops", async () => {
    const helper = new FakeHelper();
    helper.helloInfo.app_running = false;
    helper.saveHandler = async (request, pdf, onItem, h) => {
      const existing = h.items.get(request.item);
      const final = { ...makeItem(request, pdf, existing, h.helloInfo.projects, "waiting"), outcome: "added" as const };
      onItem?.(final);
      h.items.set(request.item, final);
      return final;
    };
    const { session } = makeEnv({ helper });
    await boot(session);
    session.save();
    await session.whenIdle();
    const waiting = savedView(session.state).item;
    expect(waiting.phase).toBe("waiting");
    expect(session.state.app).toBe("closed");
    expect(helper.refreshCalls).toBe(0);

    helper.helloInfo.app_running = true;
    helper.statusHandler = async (item) => ({
      ...(helper.items.get(item) as ItemState),
      phase: "done",
      outcome: "added",
      pdf: "missing",
    });
    await vi.advanceTimersByTimeAsync(5000);
    await settle();
    await session.whenIdle();
    expect(helper.refreshCalls).toBe(1);
    expect(session.state.app).toBe("running");
    expect(helper.statusCalls).toContain(waiting.item);
    expect(savedView(session.state).item.phase).toBe("done");

    await vi.advanceTimersByTimeAsync(20_000);
    await settle();
    expect(helper.refreshCalls).toBe(1);
  });

  it("refreshes after show()", async () => {
    const { helper, session } = makeEnv();
    await boot(session);
    session.save();
    await session.whenIdle();
    const itemId = savedView(session.state).item.item;
    helper.helloInfo.projects = [{ id: "p1", title: "Adaptive Retrieval" }, { id: "p9", title: "Shown" }];
    session.show();
    await session.whenIdle();
    expect(helper.showCalls).toEqual([itemId]);
    expect(helper.refreshCalls).toBe(1);
    expect(session.state.projects.map((project) => project.id)).toContain("p9");
  });

  it("retry() with no paper refreshes and recovers from app not found", async () => {
    const helper = new FakeHelper();
    helper.helloError = new Error("Specified native messaging host not found.");
    const { session } = makeEnv({ helper, tabs: [emptyTab(1, "https://example.org/empty", true)] });
    await boot(session);
    expect(session.state.app).toBe("not-found");
    expect(helper.refreshCalls).toBe(0);

    helper.helloError = null;
    helper.helloInfo.app_running = true;
    session.retry();
    await settle();
    await session.whenIdle();
    expect(helper.refreshCalls).toBe(1);
    expect(session.state.app).toBe("running");
  });
});

describe("session: a click on a loading page", () => {
  it("keeps the click and saves when the page completes", async () => {
    const url = "https://slow.example.org/paper";
    const tab: FakeTab = {
      id: 1,
      windowId: 1,
      active: true,
      url,
      title: "Slow",
      status: "loading",
      page: undefined,
    };
    const { chrome, helper, session } = makeEnv({ tabs: [tab] });
    await boot(session);
    expect(session.state.view.kind).toBe("loading");

    await clickTab(chrome, session, 1);
    expect(session.state.view.kind).toBe("loading");
    expect(helper.saves).toHaveLength(0);

    const page = pageData(url, { title: "Slow paper", authors: ["A. Author"], doi: null, arxiv: null, pdf: null });
    await chrome.updateTab(1, { status: "complete", page, title: "Slow paper" }, { status: "complete" });
    await tick(session);
    const view = savedView(session.state);
    expect(view.paper.title).toBe("Slow paper");
    expect(helper.saves).toHaveLength(1);
    expect(helper.saves[0]?.request.page?.title).toBe("Slow paper");
  });

  it("uses the click on the late retry when page data comes after complete", async () => {
    const url = "https://slow.example.org/late";
    const tab: FakeTab = {
      id: 1,
      windowId: 1,
      active: true,
      url,
      title: "Slow",
      status: "loading",
      page: undefined,
    };
    const { chrome, helper, session } = makeEnv({ tabs: [tab] });
    await boot(session);
    await clickTab(chrome, session, 1);

    await chrome.updateTab(1, { status: "complete", page: undefined, title: "Slow" }, { status: "complete" });
    await tick(session, 250);
    expect(session.state.view.kind).toBe("none");
    expect(helper.saves).toHaveLength(0);

    (chrome.tabsMap.get(1) as FakeTab).page = pageData(url, {
      title: "Late paper",
      authors: ["A. Author"],
      doi: null,
      arxiv: null,
      pdf: null,
    });
    await tick(session, 1000);
    expect(savedView(session.state).paper.title).toBe("Late paper");
    expect(helper.saves).toHaveLength(1);
  });

  it("forgets the click when the late retry finds no paper", async () => {
    const url = "https://slow.example.org/empty";
    const tab: FakeTab = {
      id: 1,
      windowId: 1,
      active: true,
      url,
      title: "Slow",
      status: "loading",
      page: undefined,
    };
    const { chrome, helper, session } = makeEnv({ tabs: [tab] });
    await boot(session);
    await clickTab(chrome, session, 1);
    await chrome.updateTab(1, { status: "complete", page: undefined, title: "Slow" }, { status: "complete" });
    await tick(session, 250);
    await tick(session, 1000);
    expect(session.state.view.kind).toBe("none");

    (chrome.tabsMap.get(1) as FakeTab).page = pageData(url, {
      title: "Too late",
      authors: ["A. Author"],
      doi: null,
      arxiv: null,
      pdf: null,
    });
    await chrome.updateTab(1, {}, { status: "complete" });
    await tick(session);
    expect(foundView(session.state).paper.title).toBe("Too late");
    expect(helper.saves).toHaveLength(0);
  });

  it("forgets the click when another tab is shown", async () => {
    const urlA = "https://slow.example.org/a";
    const urlB = "https://example.org/b";
    const tabA: FakeTab = {
      id: 1,
      windowId: 1,
      active: true,
      url: urlA,
      title: "Slow",
      status: "loading",
      page: undefined,
    };
    const tabB = articleTab(2, urlB, { title: "Paper B", doi: null, arxiv: null, pdf: null }, false);
    const { chrome, helper, session } = makeEnv({ tabs: [tabA, tabB] });
    await boot(session);
    await clickTab(chrome, session, 1);

    await chrome.activate(2);
    await tick(session);
    expect(foundView(session.state).paper.title).toBe("Paper B");

    const pageA = pageData(urlA, { title: "Paper A", authors: ["A. Author"], doi: null, arxiv: null, pdf: null });
    await chrome.updateTab(1, { status: "complete", page: pageA, title: "Paper A" }, { status: "complete" });
    await chrome.activate(1);
    await tick(session);
    expect(foundView(session.state).paper.title).toBe("Paper A");
    expect(helper.saves).toHaveLength(0);
  });

  it("forgets the click after 60 seconds", async () => {
    const url = "https://slow.example.org/old";
    const tab: FakeTab = {
      id: 1,
      windowId: 1,
      active: true,
      url,
      title: "Slow",
      status: "loading",
      page: undefined,
    };
    const { chrome, helper, session } = makeEnv({ tabs: [tab] });
    await boot(session);
    await clickTab(chrome, session, 1);
    clock += 60_001;
    const page = pageData(url, { title: "Expired", authors: ["A. Author"], doi: null, arxiv: null, pdf: null });
    await chrome.updateTab(1, { status: "complete", page, title: "Expired" }, { status: "complete" });
    await tick(session);
    expect(foundView(session.state).paper.title).toBe("Expired");
    expect(helper.saves).toHaveLength(0);
  });

  it("saves when a title change overtakes the look of the click", async () => {
    const url = "https://example.org/busy";
    const tab = articleTab(1, url, { title: "Busy paper" }, true);
    const { chrome, helper, session } = makeEnv({ tabs: [tab] });
    await boot(session);
    const gate = deferred<void>();
    const run = chrome.api.scripting.executeScript;
    let held = false;
    chrome.api.scripting.executeScript = async (injection) => {
      if (!held) {
        held = true;
        await gate.promise;
      }
      return run(injection);
    };
    await chrome.api.storage.session.set({ click: { at: clock, tabId: 1, windowId: 1 } });
    await settle();
    expect(held).toBe(true);
    await chrome.updateTab(1, { title: "Busy paper!" }, { title: "Busy paper!" });
    await vi.advanceTimersByTimeAsync(200);
    gate.resolve();
    await tick(session);
    expect(helper.saves).toHaveLength(1);
    expect(savedView(session.state).paper.title).toBe("Busy paper");
  });

  it("still saves at once when clicking a complete page", async () => {
    const { helper, session } = makeEnv();
    await boot(session);
    session.save();
    await session.whenIdle();
    expect(helper.saves).toHaveLength(1);
    expect(savedView(session.state).item.outcome).toBe("added");
  });
});

describe("session: wrong-version error from hello", () => {
  it("stays at wrong-version when the helper answers with error wrong-version", async () => {
    const helper = new FakeHelper();
    helper.helloError = new HelperError("wrong-version", "Restart your browser to finish the update.");
    const { session } = makeEnv({ helper });
    await boot(session);
    expect(session.state.app).toBe("wrong-version");
  });
});

describe("session: status while an item is working", () => {
  it("keeps asking status while the item is working and stops when it is final", async () => {
    const helper = new FakeHelper();
    helper.saveHandler = async (request, pdf, onItem, h) => {
      const existing = h.items.get(request.item);
      const waiting: ItemState = {
        ...makeItem(request, pdf, existing, h.helloInfo.projects, "waiting"),
        outcome: "added",
      };
      onItem?.(waiting);
      h.items.set(request.item, waiting);
      return waiting;
    };
    const { session } = makeEnv({ helper });
    await boot(session);
    session.save();
    await session.whenIdle();
    expect(savedView(session.state).item.phase).toBe("waiting");

    let phase: "working" | "done" = "working";
    helper.statusHandler = async (item) => ({
      ...(helper.items.get(item) as ItemState),
      phase,
      outcome: phase === "done" ? "added" : null,
    });
    window.dispatchEvent(new Event("focus"));
    await settle();
    await session.whenIdle();
    expect(helper.refreshCalls).toBe(1);
    expect(helper.statusCalls).toHaveLength(1);
    expect(session.state.view.kind).toBe("saving");
    if (session.state.view.kind === "saving") {
      expect(session.state.view.item?.phase).toBe("working");
    }

    phase = "done";
    await vi.advanceTimersByTimeAsync(5000);
    await settle();
    await session.whenIdle();
    expect(helper.refreshCalls).toBe(2);
    expect(helper.statusCalls).toHaveLength(2);
    expect(savedView(session.state).item.phase).toBe("done");

    await vi.advanceTimersByTimeAsync(15_000);
    await settle();
    expect(helper.refreshCalls).toBe(2);
  });

  it("does not ask status while a save call is in flight", async () => {
    const helper = new FakeHelper();
    const gate = deferred<void>();
    helper.saveHandler = async (request, pdf, onItem, h) => {
      const existing = h.items.get(request.item);
      onItem?.(makeItem(request, pdf, existing, h.helloInfo.projects, "working"));
      await gate.promise;
      return makeItem(request, pdf, existing, h.helloInfo.projects, "done");
    };
    const { session } = makeEnv({ helper });
    await boot(session);
    session.save();
    await settle();
    expect(session.state.view.kind).toBe("saving");
    window.dispatchEvent(new Event("focus"));
    await settle();
    expect(helper.refreshCalls).toBe(1);
    expect(helper.statusCalls).toHaveLength(0);
    gate.resolve();
    await settle();
    await session.whenIdle();
    expect(helper.statusCalls).toHaveLength(0);
  });
});

describe("session: restored items only refresh status", () => {
  const noFetch = (async () => {
    throw new Error("no fetch");
  }) as unknown as typeof fetch;

  it("does not save a restored undone item again", async () => {
    const url = "https://example.org/restored-undone";
    const spec = { title: "Restored paper", doi: null, arxiv: null, pdf: null };
    const first = makeEnv({ tabs: [articleTab(1, url, spec, true)] });
    await boot(first.session);
    first.session.save();
    await first.session.whenIdle();
    const itemId = savedView(first.session.state).item.item;
    first.session.undo();
    await first.session.whenIdle();
    expect(savedView(first.session.state).item.outcome).toBe("undone");
    const stored = Object.fromEntries(first.sessionStore.snapshot());
    first.session.dispose();

    const helper2 = new FakeHelper();
    helper2.statusHandler = async (item) => {
      const state = first.helper.items.get(item);
      if (!state) throw new Error("unknown");
      return { ...state, phase: "done", outcome: "undone" };
    };
    const chrome2 = new FakeChrome({
      session: new FakeStorage(stored),
      tabs: [articleTab(1, url, spec, true)],
    });
    const session2 = createSession(chrome2.api, { helper: helper2, fetchImpl: noFetch, now: () => clock });
    sessions.push(session2);
    await boot(session2);
    expect(helper2.statusCalls).toContain(itemId);
    expect(helper2.saves).toHaveLength(0);
    expect(savedView(session2.state).item.outcome).toBe("undone");
  });

  it("does not save a restored failed item again", async () => {
    const url = "https://example.org/restored-failed";
    const spec = { title: "Failed paper", doi: null, arxiv: null, pdf: null };
    const first = makeEnv({ tabs: [articleTab(1, url, spec, true)] });
    await boot(first.session);
    first.helper.saveHandler = async (request, pdf, onItem, h) => {
      const existing = h.items.get(request.item);
      onItem?.(makeItem(request, pdf, existing, h.helloInfo.projects, "working"));
      const failed: ItemState = {
        ...makeItem(request, pdf, existing, h.helloInfo.projects, "done"),
        phase: "failed",
        outcome: null,
        message: "Could not save this paper.",
      };
      onItem?.(failed);
      h.items.set(request.item, failed);
      return failed;
    };
    first.session.save();
    await first.session.whenIdle();
    expect(first.session.state.view.kind).toBe("failed");
    const itemId = first.helper.saves[0]?.request.item as string;
    const stored = Object.fromEntries(first.sessionStore.snapshot());
    first.session.dispose();

    const helper2 = new FakeHelper();
    helper2.statusHandler = async (item) => {
      const state = first.helper.items.get(item);
      if (!state) throw new Error("unknown");
      return state;
    };
    const chrome2 = new FakeChrome({
      session: new FakeStorage(stored),
      tabs: [articleTab(1, url, spec, true)],
    });
    const session2 = createSession(chrome2.api, { helper: helper2, fetchImpl: noFetch, now: () => clock });
    sessions.push(session2);
    await boot(session2);
    expect(helper2.statusCalls).toContain(itemId);
    expect(helper2.saves).toHaveLength(0);
    expect(session2.state.view.kind).toBe("failed");
  });
});

describe("session: project follows hello unless picked", () => {
  it("follows hello.project until the user picks a project and remembers only a pick", async () => {
    const { helper, session, sessionStore } = makeEnv();
    await boot(session);
    expect(session.state.project).toBe("p1");
    expect(sessionStore.map.get("project")).toBeNull();

    helper.helloInfo.project = "p2";
    window.dispatchEvent(new Event("focus"));
    await settle();
    await session.whenIdle();
    expect(session.state.project).toBe("p2");
    expect(sessionStore.map.get("project")).toBeNull();

    session.chooseProject("p1");
    expect(session.state.project).toBe("p1");
    expect(sessionStore.map.get("project")).toBe("p1");
    helper.helloInfo.project = "p2";
    window.dispatchEvent(new Event("focus"));
    await settle();
    await session.whenIdle();
    expect(session.state.project).toBe("p1");

    helper.helloInfo.projects = [{ id: "p2", title: "Thesis" }];
    helper.helloInfo.project = "p2";
    window.dispatchEvent(new Event("focus"));
    await settle();
    await session.whenIdle();
    expect(session.state.project).toBe("p2");
    expect(sessionStore.map.get("project")).toBeNull();
  });
});

describe("session: helper limits", () => {
  const bytes = (value: string | null | undefined): number => new TextEncoder().encode(value ?? "").length;

  it("cuts page fields to the helper limits", async () => {
    const longUrl = "https://example.org/" + "u".repeat(5000);
    const authors = Array.from({ length: 510 }, (_, i) => (i === 0 ? "A".repeat(600) : `Author ${i}`));
    const tab = articleTab(
      1,
      longUrl,
      {
        title: "T".repeat(3000),
        authors,
        year: 2020,
        doi: "10.1000/" + "d".repeat(400),
        arxiv: "a".repeat(200),
        venue: "v".repeat(800),
        pdf: null,
      },
      true,
    );
    const { helper, session } = makeEnv({ tabs: [tab] });
    await boot(session);
    session.save();
    await session.whenIdle();
    expect(helper.saves).toHaveLength(1);
    const page = helper.saves[0]?.request.page;
    expect(page).not.toBeNull();
    if (!page) return;
    expect(bytes(page.url)).toBeLessThanOrEqual(4096);
    expect(bytes(page.title)).toBeLessThanOrEqual(2048);
    expect(page.authors).toHaveLength(500);
    expect(bytes(page.authors[0])).toBeLessThanOrEqual(512);
    expect(page.authors[0]).not.toBe("");
    expect(bytes(page.doi)).toBeLessThanOrEqual(256);
    expect(bytes(page.arxiv)).toBeLessThanOrEqual(128);
    expect(bytes(page.venue)).toBeLessThanOrEqual(512);
  });

  it("cuts pasted text to 512 KiB and PDF metadata to its limits", async () => {
    const empty = makeEnv({ tabs: [emptyTab(1, "https://example.org/empty", true)] });
    await boot(empty.session);
    empty.session.paste("x".repeat(600_000));
    await empty.session.whenIdle();
    expect(bytes(empty.helper.saves[0]?.request.pasted)).toBeLessThanOrEqual(524288);
    expect(bytes(empty.helper.saves[0]?.request.pasted)).toBe(524288);

    const dropped = makeEnv({ tabs: [emptyTab(1, "https://example.org/empty", true)] });
    await boot(dropped.session);
    dropped.session.dropFile(fakeFile("f".repeat(300) + ".pdf", pdfBytes(20)));
    await dropped.session.whenIdle();
    expect(bytes(dropped.helper.saves[0]?.request.pdf?.file_name)).toBeLessThanOrEqual(255);

    const longPdfUrl = "https://example.org/" + "p".repeat(4500) + ".pdf";
    const panelFetch = new Map<string, PanelPdf>([
      [longPdfUrl, { status: 200, type: "application/pdf", bytes: pdfBytes(30) }],
    ]);
    const linked = makeEnv({
      tabs: [articleTab(1, "https://example.org/article", { title: "Long PDF link", pdf: longPdfUrl }, true)],
      panelFetch,
    });
    await boot(linked.session);
    linked.session.save();
    await linked.session.whenIdle();
    const meta = linked.helper.saves[0]?.request.pdf;
    expect(meta).toBeTruthy();
    expect(bytes(meta?.source_url)).toBeLessThanOrEqual(4096);
    expect(bytes(meta?.file_name)).toBeLessThanOrEqual(255);
  });
});

describe("session: in-page hash", () => {
  it("leaves a plain hash out of the page key and article address", async () => {
    const base = "https://example.org/paper";
    const tab = articleTab(
      1,
      base + "#sec3",
      { title: "Paper A", authors: ["A. Author"], doi: null, arxiv: null, pdf: null },
      true,
    );
    const { chrome, helper, session, sessionStore } = makeEnv({ tabs: [tab] });
    await boot(session);
    session.save();
    await session.whenIdle();
    const itemId = savedView(session.state).item.item;
    expect(helper.saves[0]?.request.page?.url).toBe(base);
    const stored = sessionStore.map.get("article") as { url?: string } | null;
    expect(stored?.url).toBe(base);

    const hashUrl = base + "#sec4";
    await chrome.updateTab(
      1,
      {
        url: hashUrl,
        title: "Paper A",
        page: pageData(hashUrl, { title: "Paper A", authors: ["A. Author"], doi: null, arxiv: null, pdf: null }),
      },
      { url: hashUrl, status: "complete" },
    );
    await tick(session);
    const view = savedView(session.state);
    expect(view.item.item).toBe(itemId);
    expect(helper.saves).toHaveLength(1);
  });

  it("keeps the hash for hash-routed pages", async () => {
    const base = "https://example.org/app";
    const firstUrl = base + "#/paperA";
    const tab = articleTab(
      1,
      firstUrl,
      { title: "Route A", authors: ["A. Author"], doi: null, arxiv: null, pdf: null },
      true,
    );
    const { chrome, helper, session } = makeEnv({ tabs: [tab] });
    await boot(session);
    session.save();
    await session.whenIdle();
    expect(helper.saves[0]?.request.page?.url).toBe(firstUrl);

    const secondUrl = base + "#/paperB";
    await chrome.updateTab(
      1,
      {
        url: secondUrl,
        title: "Route B",
        page: pageData(secondUrl, { title: "Route B", authors: ["A. Author"], doi: null, arxiv: null, pdf: null }),
      },
      { url: secondUrl, status: "complete" },
    );
    await tick(session);
    expect(foundView(session.state).paper.title).toBe("Route B");
    expect(helper.saves).toHaveLength(1);

    const bangUrl = base + "#!/paperC";
    await chrome.updateTab(
      1,
      {
        url: bangUrl,
        title: "Route C",
        page: pageData(bangUrl, { title: "Route C", authors: ["A. Author"], doi: null, arxiv: null, pdf: null }),
      },
      { url: bangUrl, status: "complete" },
    );
    await tick(session);
    expect(foundView(session.state).paper.title).toBe("Route C");
    expect(helper.saves).toHaveLength(1);
  });
});

describe("session: manifest version_name", () => {
  it("sends version_name in hello when the manifest has a prerelease version", async () => {
    const chrome = new FakeChrome();
    chrome.manifestVersion = "0.11.0";
    chrome.manifestVersionName = "0.11.0-rc.1";
    const hellos: Request[] = [];
    chrome.onNativePort = (port) => {
      port.onPost = (message) => {
        const request = message as Request;
        if (request.body.type !== "hello") return;
        hellos.push(request);
        port.emit({
          re: request.seq,
          body: {
            type: "hello",
            protocol: 1,
            app_version: "0.11.0-rc.1",
            extension_version: "0.11.0-rc.1",
            app_running: true,
            projects: [{ id: "p1", title: "Adaptive Retrieval" }],
            project: "p1",
          },
        });
      };
    };
    const noFetch = (async () => {
      throw new Error("no fetch");
    }) as unknown as typeof fetch;
    const session = createSession(chrome.api, { fetchImpl: noFetch, now: () => clock });
    sessions.push(session);
    await boot(session);
    expect(hellos).toHaveLength(1);
    const body = hellos[0]?.body as { type: string; extension_version?: string };
    expect(body.extension_version).toBe("0.11.0-rc.1");
  });
});

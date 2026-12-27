import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { MAX_PDF_BYTES, type PanelPdf } from "./pdf";
import type { ItemState, SaveRequest } from "./protocol";
import { createSession, type Session } from "./session";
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
  const fetchImpl = (async (input: RequestInfo | URL) => {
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
  }) as typeof fetch;
  const session = createSession(chrome.api, { helper, fetchImpl, now: () => clock });
  sessions.push(session);
  return { chrome, helper, session, sessionStore, panelFetch };
}

async function boot(session: Session): Promise<void> {
  await session.ready;
  await session.whenIdle();
}

async function clickTab(chrome: FakeChrome, session: Session, tabId: number): Promise<void> {
  await chrome.session.set({ click: { at: clock, tabId } });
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
    await chrome.session.set({ click: { at: clock, tabId: 1 } });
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
    const store = new FakeStorage({ click: { at: clock, tabId: 1 } });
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

    await chrome.session.set({ click: { at: clock, tabId: 1 } });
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

    await chrome.session.set({ click: { at: clock, tabId: 1 } });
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
    await chrome.session.set({ click: { at: clock, tabId: 1 } });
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
    await chrome.session.set({ click: { at: clock, tabId: 1 } });
    await settle();
    await session.whenIdle();
    const failed = session.state.view;
    expect(failed.kind).toBe("failed");
    if (failed.kind === "failed") expect(failed.message).toContain("Open Paper Writer");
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

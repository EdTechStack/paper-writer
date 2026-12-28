import { afterEach, describe, expect, it, vi } from "vitest";
import type { ChromePort, StorageArea } from "./chrome";
import {
  HelperClient,
  HelperError,
  PENDING_RELOAD_KEY,
  PROTOCOL_RELOAD_KEY,
  RELOAD_KEY,
  isNotFound,
  type HelloInfo,
} from "./client";
import type { ItemState, Request, RequestBody, ReplyBody, SaveRequest } from "./protocol";

class FakePort implements ChromePort {
  posted: Request[] = [];
  onPost: (message: Request, port: FakePort) => void = () => {};
  closed = false;
  private messageListeners: Array<(message: unknown) => void> = [];
  private disconnectListeners: Array<() => void> = [];

  onMessage = {
    addListener: (listener: (message: unknown) => void): void => {
      this.messageListeners.push(listener);
    },
  };
  onDisconnect = {
    addListener: (listener: () => void): void => {
      this.disconnectListeners.push(listener);
    },
  };

  postMessage(message: unknown): void {
    if (this.closed) throw new Error("Port closed");
    const request = message as Request;
    this.posted.push(request);
    this.onPost(request, this);
  }

  emit(message: unknown): void {
    for (const listener of this.messageListeners) listener(message);
  }

  reply(request: Request, body: ReplyBody): void {
    this.emit({ re: request.seq, body });
  }

  disconnect(): void {
    this.closed = true;
    for (const listener of this.disconnectListeners) listener();
  }
}

function memoryStorage(): StorageArea & { map: Map<string, unknown> } {
  const map = new Map<string, unknown>();
  return {
    map,
    get: async (key) => {
      if (typeof key === "string") return map.has(key) ? { [key]: map.get(key) } : {};
      if (Array.isArray(key)) {
        const out: Record<string, unknown> = {};
        for (const name of key) if (map.has(String(name))) out[String(name)] = map.get(String(name));
        return out;
      }
      return {};
    },
    set: async (items) => {
      for (const [key, value] of Object.entries(items)) map.set(key, value);
    },
  };
}

function helloBody(overrides: Partial<HelloInfo> = {}): HelloInfo {
  return {
    protocol: 1,
    app_version: "0.10.0",
    extension_version: "0.10.0",
    app_running: true,
    projects: [{ id: "p1", title: "Adaptive Retrieval" }],
    project: "p1",
    ...overrides,
  };
}

function itemBody(overrides: Partial<ItemState> = {}): ItemState {
  return {
    item: "01ARZ3NDEKTSV4RRFFQ69G5FAV",
    phase: "done",
    outcome: "added",
    project: { id: "p1", title: "Adaptive Retrieval" },
    citekey: "vaswani2017",
    title: "Attention Is All You Need",
    authors_short: "Vaswani, Shazeer, et al.",
    year: 2017,
    entry: "ok",
    pdf: "ok",
    message: null,
    ...overrides,
  };
}

function autoHello(port: FakePort, overrides: Partial<HelloInfo> = {}): void {
  const previous = port.onPost;
  port.onPost = (request, p) => {
    if (request.body.type === "hello") {
      p.reply(request, { type: "hello", ...helloBody(overrides) });
    } else {
      previous(request, p);
    }
  };
}

function makeClient(
  connect: (host: string) => ChromePort,
  overrides: Partial<ConstructorParameters<typeof HelperClient>[0]> = {},
): HelperClient {
  return new HelperClient({
    connectNative: connect,
    browser: "chrome",
    extensionVersion: "0.10.0",
    storageLocal: memoryStorage(),
    reload: vi.fn(),
    ...overrides,
  });
}

afterEach(() => {
  vi.useRealTimers();
});

describe("HelperClient hello", () => {
  it("numbers requests, sends protocol, browser and extension version, and repeats hello until answered", async () => {
    vi.useFakeTimers();
    const port = new FakePort();
    let hellos = 0;
    port.onPost = (request, p) => {
      if (request.body.type === "hello") {
        hellos++;
        if (hellos === 3) p.reply(request, { type: "hello", ...helloBody() });
      }
    };
    const client = makeClient(() => port, { helloRetryMs: 100, helloAttempts: 5 });
    const promise = client.hello();
    await vi.advanceTimersByTimeAsync(100);
    expect(hellos).toBe(2);
    await vi.advanceTimersByTimeAsync(100);
    const hello = await promise;
    expect(hellos).toBe(3);
    expect(hello.projects).toEqual([{ id: "p1", title: "Adaptive Retrieval" }]);
    const helloRequests = port.posted.filter((request) => request.body.type === "hello");
    expect(helloRequests).toHaveLength(3);
    expect(helloRequests[0]).toMatchObject({
      protocol: 1,
      seq: 1,
      body: { type: "hello", browser: "chrome", extension_version: "0.10.0" },
    });
    expect(new Set(helloRequests.map((r) => r.seq)).size).toBe(1);
  });

  it("gives a clear error when the helper never answers", async () => {
    vi.useFakeTimers();
    const port = new FakePort();
    const client = makeClient(() => port, { helloRetryMs: 50, helloAttempts: 3 });
    const promise = client.hello();
    const expectation = expect(promise).rejects.toMatchObject({
      code: "not-found",
      message: "The helper does not answer",
    });
    await vi.advanceTimersByTimeAsync(200);
    await expectation;
    expect(port.posted).toHaveLength(3);
  });

  it("remembers another extension version and does not reload while the panel is open", async () => {
    const storage = memoryStorage();
    const newPort = (version: string, browserVersion = "0.10.0"): FakePort => {
      const port = new FakePort();
      autoHello(port, { extension_version: version, app_version: browserVersion });
      return port;
    };

    const reload1 = vi.fn();
    const c1 = makeClient(() => newPort("0.11.0"), { storageLocal: storage, reload: reload1 });
    await c1.hello();
    expect(reload1).not.toHaveBeenCalled();
    expect(storage.map.get(PENDING_RELOAD_KEY)).toBe("0.11.0");
    expect(storage.map.get(RELOAD_KEY)).toBeUndefined();

    // After the background reloaded (on panel close), the same version is not queued again.
    storage.map.set(RELOAD_KEY, "0.11.0");
    storage.map.delete(PENDING_RELOAD_KEY);
    const reload2 = vi.fn();
    const c2 = makeClient(() => newPort("0.11.0"), { storageLocal: storage, reload: reload2 });
    await c2.hello();
    expect(reload2).not.toHaveBeenCalled();
    expect(storage.map.get(PENDING_RELOAD_KEY)).toBeUndefined();

    const reload3 = vi.fn();
    const c3 = makeClient(() => newPort("0.12.0"), { storageLocal: storage, reload: reload3 });
    await c3.hello();
    expect(reload3).not.toHaveBeenCalled();
    expect(storage.map.get(PENDING_RELOAD_KEY)).toBe("0.12.0");
  });

  it("queues a reload from 0.11.0-rc.1 to 0.11.0-rc.2", async () => {
    const storage = memoryStorage();
    const port = new FakePort();
    autoHello(port, { extension_version: "0.11.0-rc.2" });
    const reload = vi.fn();
    const client = makeClient(() => port, {
      storageLocal: storage,
      reload,
      extensionVersion: "0.11.0-rc.1",
    });
    await client.hello();
    expect(reload).not.toHaveBeenCalled();
    expect(storage.map.get(PENDING_RELOAD_KEY)).toBe("0.11.0-rc.2");
  });

  it("reloads at once, once, for another protocol number", async () => {
    const storage = memoryStorage();
    const newPort = (protocol: number): FakePort => {
      const port = new FakePort();
      autoHello(port, { protocol });
      return port;
    };
    const reload1 = vi.fn();
    const c1 = makeClient(() => newPort(2), { storageLocal: storage, reload: reload1 });
    await c1.hello();
    expect(reload1).toHaveBeenCalledTimes(1);
    expect(storage.map.get(PROTOCOL_RELOAD_KEY)).toBe("2");
    expect(storage.map.get(PENDING_RELOAD_KEY)).toBeUndefined();

    const reload2 = vi.fn();
    const c2 = makeClient(() => newPort(2), { storageLocal: storage, reload: reload2 });
    await c2.hello();
    expect(reload2).not.toHaveBeenCalled();

    const reload3 = vi.fn();
    const c3 = makeClient(() => newPort(3), { storageLocal: storage, reload: reload3 });
    await c3.hello();
    expect(reload3).toHaveBeenCalledTimes(1);
    expect(storage.map.get(PROTOCOL_RELOAD_KEY)).toBe("3");
  });

  it("reloads once per own extension version when hello answers error wrong-version", async () => {
    const storage = memoryStorage();
    const errorPort = (): FakePort => {
      const port = new FakePort();
      port.onPost = (request, p) => {
        if (request.body.type === "hello") {
          p.reply(request, {
            type: "error",
            code: "wrong-version",
            message: "Restart your browser to finish the update.",
          });
        }
      };
      return port;
    };

    const reload1 = vi.fn();
    const c1 = makeClient(errorPort, {
      storageLocal: storage,
      reload: reload1,
      extensionVersion: "0.10.0",
    });
    await expect(c1.hello()).rejects.toMatchObject({ code: "wrong-version" });
    expect(reload1).toHaveBeenCalledTimes(1);
    expect(storage.map.get(PROTOCOL_RELOAD_KEY)).toBe("0.10.0");

    const reload2 = vi.fn();
    const c2 = makeClient(errorPort, {
      storageLocal: storage,
      reload: reload2,
      extensionVersion: "0.10.0",
    });
    await expect(c2.hello()).rejects.toMatchObject({ code: "wrong-version" });
    expect(reload2).not.toHaveBeenCalled();
    expect(storage.map.get(PROTOCOL_RELOAD_KEY)).toBe("0.10.0");

    const reload3 = vi.fn();
    const c3 = makeClient(errorPort, {
      storageLocal: storage,
      reload: reload3,
      extensionVersion: "0.11.0",
    });
    await expect(c3.hello()).rejects.toMatchObject({ code: "wrong-version" });
    expect(reload3).toHaveBeenCalledTimes(1);
    expect(storage.map.get(PROTOCOL_RELOAD_KEY)).toBe("0.11.0");
  });

  it("refresh asks a new hello on the open port", async () => {
    const port = new FakePort();
    autoHello(port);
    const onHello = vi.fn();
    const client = makeClient(() => port);
    client.onHello = onHello;
    const first = await client.hello();
    expect(first.projects).toHaveLength(1);
    port.onPost = (request, p) => {
      if (request.body.type === "hello") {
        p.reply(request, {
          type: "hello",
          ...helloBody({ projects: [{ id: "p1", title: "Adaptive Retrieval" }, { id: "p3", title: "New project" }] }),
        });
      }
    };
    const refreshed = await client.refresh();
    expect(refreshed.projects).toHaveLength(2);
    expect(port.posted.filter((m) => m.body.type === "hello")).toHaveLength(2);
    expect(new Set(port.posted.filter((m) => m.body.type === "hello").map((m) => m.seq)).size).toBe(2);
    expect(onHello).toHaveBeenCalledTimes(2);
  });

  it("refresh reconnects when the open port fails", async () => {
    const port1 = new FakePort();
    const port2 = new FakePort();
    autoHello(port1);
    autoHello(port2);
    const queue = [port1, port2];
    let connects = 0;
    const client = new HelperClient({
      connectNative: () => {
        connects++;
        const port = queue.shift();
        if (!port) throw new Error("no port");
        return port;
      },
      browser: "chrome",
      extensionVersion: "0.10.0",
      storageLocal: memoryStorage(),
      reload: vi.fn(),
      lastError: () => ({ message: "The helper stopped" }),
    });
    await client.hello();
    expect(connects).toBe(1);
    port1.onPost = (request, p) => {
      if (request.body.type === "hello") {
        p.disconnect();
      }
    };
    const hello = await client.refresh();
    expect(connects).toBe(2);
    expect(hello.projects).toHaveLength(1);
    expect(port2.posted.filter((m) => m.body.type === "hello")).toHaveLength(1);
  });

  it("turns a missing helper into a clear not-found error", async () => {
    const client = makeClient(() => {
      throw new Error("Specified native messaging host not found.");
    });
    await expect(client.hello()).rejects.toMatchObject({ code: "not-found" });
    try {
      await client.hello();
    } catch (error) {
      expect(isNotFound(error)).toBe(true);
    }
  });
});

describe("HelperClient requests", () => {
  it("sends PDF pieces of at most 256 KB before base64 and streams save answers", async () => {
    const port = new FakePort();
    const item = itemBody();
    port.onPost = (request, p) => {
      if (request.body.type === "hello") {
        p.reply(request, { type: "hello", ...helloBody() });
      } else if (request.body.type === "piece") {
        p.reply(request, { type: "ok" });
      } else if (request.body.type === "save") {
        p.reply(request, { type: "item", ...itemBody({ phase: "working", outcome: null, pdf: "pending" }) });
        p.reply(request, { type: "item", ...item });
      }
    };
    const client = makeClient(() => port);
    const bytes = new Uint8Array(600_000);
    bytes.set(new TextEncoder().encode("%PDF-1.4"));
    const request: SaveRequest = {
      item: item.item,
      project: "p1",
      page: { url: "https://arxiv.org/abs/1706.03762", title: "Attention", authors: [], year: 2017, doi: null, arxiv: "1706.03762", venue: null },
      pasted: null,
      pdf: { file_name: "paper.pdf", source_url: "https://arxiv.org/pdf/1706.03762", bytes: bytes.length },
    };
    const seen: ItemState[] = [];
    const final = await client.save(request, bytes, (state) => seen.push(state));
    expect(final.phase).toBe("done");
    expect(seen.map((s) => s.phase)).toEqual(["working", "done"]);

    const messages = port.posted;
    expect(messages.map((m) => m.seq)).toEqual([1, 2, 3, 4, 5]);
    const pieces = messages.filter((m) => m.body.type === "piece");
    expect(pieces).toHaveLength(3);
    const sizes = pieces.map((m) => {
      const body = m.body as Extract<RequestBody, { type: "piece" }>;
      return atob(body.data).length;
    });
    expect(sizes).toEqual([256 * 1024, 256 * 1024, 600_000 - 2 * 256 * 1024]);
    const save = messages.at(-1)?.body as Extract<RequestBody, { type: "save" }>;
    expect(save).toMatchObject({ type: "save", item: item.item, project: "p1", pdf: request.pdf });
  });

  it("ends a save with a clear error when a PDF piece has no answer for 30 s", async () => {
    vi.useFakeTimers();
    const port = new FakePort();
    port.onPost = (request, p) => {
      if (request.body.type === "hello") p.reply(request, { type: "hello", ...helloBody() });
      // pieces are never answered
    };
    const client = makeClient(() => port);
    const bytes = new Uint8Array(16);
    bytes.set(new TextEncoder().encode("%PDF-1.4"));
    let settled = false;
    const promise = client.save(
      {
        item: itemBody().item,
        project: null,
        page: null,
        pasted: null,
        pdf: { file_name: "paper.pdf", source_url: "https://example.org/paper.pdf", bytes: 16 },
      },
      bytes,
    );
    promise.then(
      () => {
        settled = true;
      },
      () => {
        settled = true;
      },
    );
    await vi.advanceTimersByTimeAsync(0);
    expect(port.posted.some((m) => m.body.type === "piece")).toBe(true);
    await vi.advanceTimersByTimeAsync(29_999);
    expect(settled).toBe(false);
    await vi.advanceTimersByTimeAsync(1);
    expect(settled).toBe(true);
    await expect(promise).rejects.toMatchObject({
      code: "timeout",
      message: "The PDF piece was not answered in 30 seconds. Try again.",
    });
  });

  it("does not time out a save that itself takes a long time", async () => {
    vi.useFakeTimers();
    const port = new FakePort();
    let saveRequest: Request | null = null;
    port.onPost = (request, p) => {
      if (request.body.type === "hello") p.reply(request, { type: "hello", ...helloBody() });
      else if (request.body.type === "piece") p.reply(request, { type: "ok" });
      else if (request.body.type === "save") saveRequest = request;
    };
    const client = makeClient(() => port);
    const bytes = new Uint8Array(16);
    bytes.set(new TextEncoder().encode("%PDF-1.4"));
    let settled = false;
    const promise = client.save(
      {
        item: itemBody().item,
        project: null,
        page: null,
        pasted: null,
        pdf: { file_name: "paper.pdf", source_url: "https://example.org/paper.pdf", bytes: 16 },
      },
      bytes,
    );
    promise.then(
      () => {
        settled = true;
      },
      () => {
        settled = true;
      },
    );
    await vi.advanceTimersByTimeAsync(0);
    await vi.advanceTimersByTimeAsync(60_000);
    expect(settled).toBe(false);
    expect(saveRequest).not.toBeNull();
    port.reply(saveRequest as unknown as Request, { type: "item", ...itemBody() });
    await expect(promise).resolves.toMatchObject({ phase: "done" });
  });

  it("ignores answers with an unknown re", async () => {
    const port = new FakePort();
    autoHello(port);
    port.onPost = (request, p) => {
      if (request.body.type === "hello") {
        p.reply(request, { type: "hello", ...helloBody() });
      } else if (request.body.type === "status") {
        p.emit({ re: 9999, body: { type: "item", ...itemBody() } });
        p.reply(request, { type: "item", ...itemBody() });
      }
    };
    const client = makeClient(() => port);
    const state = await client.status(itemBody().item);
    expect(state.item).toBe(itemBody().item);
  });

  it("turns an error answer into a HelperError with its code", async () => {
    const port = new FakePort();
    port.onPost = (request, p) => {
      if (request.body.type === "hello") {
        p.reply(request, { type: "hello", ...helloBody() });
      } else {
        p.reply(request, { type: "error", code: "not-a-pdf", message: "This is not a PDF" });
      }
    };
    const client = makeClient(() => port);
    await expect(
      client.save(
        {
          item: itemBody().item,
          project: null,
          page: null,
          pasted: null,
          pdf: { file_name: null, source_url: null, bytes: 8 },
        },
        new Uint8Array(8),
      ),
    ).rejects.toMatchObject({ code: "not-a-pdf", message: "This is not a PDF" });
  });

  it("reconnects after the helper stops and says hello again", async () => {
    const port1 = new FakePort();
    const port2 = new FakePort();
    const queue = [port1, port2];
    let connectCalls = 0;
    let lastError: { message: string } | undefined;
    port1.onPost = (request, p) => {
      if (request.body.type === "hello") {
        p.reply(request, { type: "hello", ...helloBody() });
      } else if (request.body.type === "save") {
        lastError = { message: "The helper stopped" };
        p.disconnect();
      }
    };
    port2.onPost = (request, p) => {
      if (request.body.type === "hello") p.reply(request, { type: "hello", ...helloBody() });
      else if (request.body.type === "status") p.reply(request, { type: "item", ...itemBody() });
    };
    const client = new HelperClient({
      connectNative: () => {
        connectCalls++;
        const port = queue.shift();
        if (!port) throw new Error("no more ports");
        return port;
      },
      browser: "chrome",
      extensionVersion: "0.10.0",
      storageLocal: memoryStorage(),
      reload: vi.fn(),
      lastError: () => lastError,
    });
    await expect(
      client.save(
        {
          item: itemBody().item,
          project: null,
          page: null,
          pasted: "10.1000/test",
          pdf: null,
        },
        null,
      ),
    ).rejects.toMatchObject({ code: "disconnected" });
    expect(connectCalls).toBe(1);
    expect(port1.posted.some((m) => m.body.type === "save")).toBe(true);

    // A new port, a new hello, then the request works.
    const state = await client.status(itemBody().item);
    expect(state.item).toBe(itemBody().item);
    expect(connectCalls).toBe(2);
    expect(port2.posted.some((m) => m.body.type === "hello")).toBe(true);
  });

  it("uses lastError text for a disconnect and classifies missing host", async () => {
    const port = new FakePort();
    port.onPost = (request, p) => {
      if (request.body.type === "hello") p.reply(request, { type: "hello", ...helloBody() });
      else {
        lastError = { message: "Specified native messaging host not found." };
        p.disconnect();
      }
    };
    let lastError: { message: string } | undefined;
    const client = makeClient(() => port, { lastError: () => lastError });
    let caught: unknown;
    try {
      await client.status(itemBody().item);
    } catch (error) {
      caught = error;
    }
    expect(caught).toBeInstanceOf(HelperError);
    expect(caught).toMatchObject({ code: "not-found" });
  });

  it("waits for terminal item answers for undo and move, and sends show", async () => {
    const port = new FakePort();
    port.onPost = (request, p) => {
      if (request.body.type === "hello") {
        p.reply(request, { type: "hello", ...helloBody() });
      } else if (request.body.type === "undo") {
        p.reply(request, { type: "item", ...itemBody({ phase: "working", outcome: null }) });
        p.reply(request, { type: "item", ...itemBody({ outcome: "undone" }) });
      } else if (request.body.type === "move") {
        p.reply(request, { type: "item", ...itemBody({ project: { id: "p2", title: "Thesis" } }) });
      } else if (request.body.type === "show") {
        p.reply(request, { type: "ok" });
      }
    };
    const client = makeClient(() => port);
    expect((await client.undo(itemBody().item)).outcome).toBe("undone");
    expect((await client.move(itemBody().item, "p2")).project?.id).toBe("p2");
    await client.show(itemBody().item);
    const show = port.posted.find((m) => m.body.type === "show");
    expect(show?.body).toEqual({ type: "show", item: itemBody().item });
  });
});

import { describe, expect, it, vi } from "vitest";
import { DecodeQueue, ImageCache, PageSlot } from "../swap";

/** A loader whose decodes resolve/reject on demand. */
function controlledLoader() {
  const pending = new Map<string, { resolve: () => void; reject: () => void }>();
  const started: string[] = [];
  const load = (url: string) =>
    new Promise<HTMLImageElement>((resolve, reject) => {
      started.push(url);
      const img = document.createElement("img");
      img.dataset.url = url;
      pending.set(url, { resolve: () => resolve(img), reject: () => reject(new Error("decode")) });
    });
  return { load, pending, started };
}

const flush = () => new Promise((r) => setTimeout(r, 0));

describe("DecodeQueue", () => {
  it("runs at most 3 decodes at once", async () => {
    const l = controlledLoader();
    const q = new DecodeQueue(l.load, 3);
    for (const u of ["a", "b", "c", "d", "e"]) q.request(u);
    expect(l.started).toEqual(["a", "b", "c"]);
    expect(q.running).toBe(3);
    l.pending.get("a")!.resolve();
    await flush();
    expect(l.started).toEqual(["a", "b", "c", "d"]);
    expect(q.running).toBe(3);
  });

  it("starts the highest-priority (visible) page first", async () => {
    const l = controlledLoader();
    const q = new DecodeQueue(l.load, 1);
    q.request("busy");
    q.request("far", () => 10);
    q.request("visible", () => 0);
    q.request("near", () => 1);
    l.pending.get("busy")!.resolve();
    await flush();
    expect(l.started[1]).toBe("visible");
  });

  it("cancelled requests never start and resolve null", async () => {
    const l = controlledLoader();
    const q = new DecodeQueue(l.load, 1);
    q.request("busy");
    const r = q.request("gone");
    r.cancel();
    expect(await r.promise).toBeNull();
    l.pending.get("busy")!.resolve();
    await flush();
    expect(l.started).toEqual(["busy"]);
  });
});

describe("PageSlot: decode, then swap atomically", () => {
  const setup = () => {
    const l = controlledLoader();
    const mounted: Array<{ url: string; fadeIn: boolean }> = [];
    const swapped = vi.fn();
    const slot = new PageSlot(new DecodeQueue(l.load), new ImageCache(8), {
      mount: (img, fadeIn) => mounted.push({ url: img.dataset.url!, fadeIn }),
      swapped,
    });
    return { l, mounted, swapped, slot };
  };

  it("keeps the old page on screen until the new image is decoded (no flash)", async () => {
    const { l, mounted, swapped, slot } = setup();
    slot.want("p1@h1");
    l.pending.get("p1@h1")!.resolve();
    await flush();
    expect(mounted).toEqual([{ url: "p1@h1", fadeIn: true }]);

    slot.want("p1@h2");
    await flush();
    // Still showing h1: nothing was mounted while h2 decodes.
    expect(mounted).toHaveLength(1);
    expect(slot.shown).toBe("p1@h1");

    l.pending.get("p1@h2")!.resolve();
    await flush();
    expect(mounted[1]).toEqual({ url: "p1@h2", fadeIn: false });
    expect(slot.shown).toBe("p1@h2");
    expect(swapped).toHaveBeenCalledTimes(1);
  });

  it("drops superseded decodes (fast typing) and shows only the latest", async () => {
    const { l, mounted, slot } = setup();
    slot.want("h1");
    l.pending.get("h1")!.resolve();
    await flush();
    slot.want("h2");
    slot.want("h3");
    l.pending.get("h3")!.resolve();
    await flush();
    l.pending.get("h2")?.resolve();
    await flush();
    expect(mounted.map((m) => m.url)).toEqual(["h1", "h3"]);
    expect(slot.shown).toBe("h3");
  });

  it("a failed decode keeps the last good page", async () => {
    const { l, mounted, slot } = setup();
    slot.want("h1");
    l.pending.get("h1")!.resolve();
    await flush();
    slot.want("h2");
    l.pending.get("h2")!.reject();
    await flush();
    expect(mounted.map((m) => m.url)).toEqual(["h1"]);
    expect(slot.shown).toBe("h1");
  });

  it("cached images mount synchronously without fading (page scrolled back into view)", async () => {
    const l = controlledLoader();
    const cache = new ImageCache(8);
    const queue = new DecodeQueue(l.load);
    const first: string[] = [];
    const a = new PageSlot(queue, cache, { mount: (img) => first.push(img.dataset.url!) });
    a.want("h1");
    l.pending.get("h1")!.resolve();
    await flush();
    a.dispose();
    const second: Array<[string, boolean]> = [];
    const b = new PageSlot(queue, cache, { mount: (img, fade) => second.push([img.dataset.url!, fade]) });
    b.want("h1");
    expect(second).toEqual([["h1", false]]);
    expect(l.started).toEqual(["h1"]);
  });

  it("LRU cache evicts the least recently used image", () => {
    const c = new ImageCache(2);
    const img = () => document.createElement("img");
    c.set("a", img());
    c.set("b", img());
    c.get("a");
    c.set("c", img());
    expect(c.has("a")).toBe(true);
    expect(c.has("b")).toBe(false);
  });
});

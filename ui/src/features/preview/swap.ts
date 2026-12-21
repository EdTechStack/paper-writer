/**
 * Flicker-free page images (Issue 2 §3, overview §8 rule 8). A new page image
 * is decoded off-screen (`img.decode()`) and only then put into the DOM in
 * place of the old one, so the old page stays fully visible until the new one
 * can paint in the same frame. At most 3 decodes run at once (heavy SVGs);
 * visible pages go first.
 */
import { markMs } from "~/lib/perfMarks";

export type Loader = (url: string) => Promise<HTMLImageElement>;

/** Real loader: an off-DOM `<img>` decoded before it is handed out. */
export const decodeImage: Loader = (url) => {
  const img = new Image();
  img.decoding = "async";
  img.draggable = false;
  img.alt = "";
  img.src = url;
  if (typeof img.decode === "function") return img.decode().then(() => img);
  return new Promise((resolve, reject) => {
    img.onload = () => resolve(img);
    img.onerror = reject;
  });
};

type Job = {
  url: string;
  priority: () => number;
  resolve: (img: HTMLImageElement | null) => void;
  cancelled: boolean;
};

/** Bounded-concurrency decode queue; lower `priority()` runs first (evaluated when a slot frees up). */
export class DecodeQueue {
  private pending: Job[] = [];
  private active = 0;
  private inflight = new Map<string, Promise<HTMLImageElement | null>>();

  constructor(
    private readonly load: Loader = decodeImage,
    readonly max = 3,
  ) {}

  get running() {
    return this.active;
  }

  get queued() {
    return this.pending.filter((j) => !j.cancelled).length;
  }

  /** Resolves with the decoded image, or `null` if decoding failed or the request was cancelled first. */
  request(url: string, priority: () => number = () => 0): { promise: Promise<HTMLImageElement | null>; cancel: () => void } {
    let job!: Job;
    const promise = new Promise<HTMLImageElement | null>((resolve) => {
      job = { url, priority, resolve, cancelled: false };
    });
    this.pending.push(job);
    this.pump();
    return {
      promise,
      cancel: () => {
        if (job.cancelled) return;
        job.cancelled = true;
        job.resolve(null);
      },
    };
  }

  private pump() {
    this.pending = this.pending.filter((j) => !j.cancelled);
    while (this.active < this.max && this.pending.length) {
      let bi = 0;
      for (let i = 1; i < this.pending.length; i++) if (this.pending[i]!.priority() < this.pending[bi]!.priority()) bi = i;
      const job = this.pending.splice(bi, 1)[0]!;
      this.active++;
      // Two slots asking for the same URL share one decode.
      let p = this.inflight.get(job.url);
      if (!p) {
        const started = performance.now();
        p = this.load(job.url).then(
          (img) => {
            markMs("preview.decodeWall", performance.now() - started);
            return img;
          },
          () => {
            markMs("preview.decodeWall", performance.now() - started);
            return null;
          },
        );
        this.inflight.set(job.url, p);
      }
      void p.then((img) => {
        this.inflight.delete(job.url);
        this.active--;
        if (!job.cancelled) job.resolve(img);
        this.pump();
      });
    }
  }
}

/** Small LRU of decoded images, so pages scrolled back into view show instantly. */
export class ImageCache {
  private map = new Map<string, HTMLImageElement>();
  constructor(readonly capacity = 32) {}

  get(url: string): HTMLImageElement | undefined {
    const img = this.map.get(url);
    if (img) {
      this.map.delete(url);
      this.map.set(url, img);
    }
    return img;
  }

  set(url: string, img: HTMLImageElement) {
    this.map.delete(url);
    this.map.set(url, img);
    while (this.map.size > this.capacity) this.map.delete(this.map.keys().next().value!);
  }

  has(url: string) {
    return this.map.has(url);
  }
}

export type SlotHooks = {
  /**
   * Put `img` into the page frame, replacing whatever is shown (one synchronous
   * DOM op). `fadeIn`: first image of a frame that had to be decoded (the
   * skeleton cross-fades to it); swaps and cache hits never fade.
   */
  mount: (img: HTMLImageElement, fadeIn: boolean) => void;
  /** A re-rendered page replaced an older image (perf probe). */
  swapped?: () => void;
  priority?: () => number;
};

/**
 * One page frame's image state: `shown` stays on screen until `wanted` is
 * decoded, then both flip in one step. Out-of-date decodes are dropped.
 */
export class PageSlot {
  shown: string | null = null;
  wanted: string | null = null;
  private cancel: (() => void) | null = null;

  constructor(
    private readonly queue: DecodeQueue,
    private readonly cache: ImageCache,
    private readonly hooks: SlotHooks,
  ) {}

  want(url: string) {
    if (url === this.wanted) return;
    this.wanted = url;
    this.cancel?.();
    this.cancel = null;
    if (url === this.shown) return;
    const cached = this.cache.get(url);
    if (cached) {
      this.commit(url, cached, false);
      return;
    }
    const req = this.queue.request(url, this.hooks.priority);
    this.cancel = req.cancel;
    void req.promise.then((img) => {
      if (!img || this.wanted !== url) return; // failed (keep the old page) or superseded
      this.cancel = null;
      this.cache.set(url, img);
      this.commit(url, img, true);
    });
  }

  private commit(url: string, img: HTMLImageElement, decoded: boolean) {
    const first = this.shown === null;
    this.shown = url;
    this.hooks.mount(img, first && decoded);
    if (!first) this.hooks.swapped?.();
  }

  dispose() {
    this.cancel?.();
    this.cancel = null;
    this.wanted = null;
  }
}

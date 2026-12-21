import { Match, Switch, createEffect, createSignal, onCleanup, onMount } from "solid-js";
import { initPlatform, platform } from "~/lib/os";
import { platformOrder, platforms, type PlatformId } from "~/data/platforms";
import { product } from "~/data/product";
import { screenRects } from "./screens";
import { heroFrame, progressFromScroll, type ElementTransform, type Rect } from "./zoom";
import styles from "./Hero.module.css";

export type HeroControlsProps = {
  /** Fired once when scroll progress reaches `startThreshold` (screen animation start). */
  onStart?: () => void;
  startThreshold?: number;
};

export default function HeroControls(props: HeroControlsProps) {
  let barEl!: HTMLDivElement;
  const [root, setRoot] = createSignal<HTMLElement | null>(null);

  let laptopEl: HTMLElement | null = null;
  let copyEl: HTMLElement | null = null;
  let wrapEl: HTMLElement | null = null;
  let stageInner: HTMLElement | null = null;
  let currentOs: PlatformId | null = null;
  let metrics: {
    width: number;
    height: number;
    pinStart: number;
    distance: number;
    heroHeight: number;
    stageScale: number;
    laptop: Rect;
    bottomInset: number;
  } = {
    width: 1440,
    height: 900,
    pinStart: 0,
    distance: 1,
    heroHeight: 1000,
    stageScale: 1,
    laptop: { x: 120, y: 126, width: 1200, height: 967 },
    bottomInset: 84,
  };
  let progress = 0;
  let started = false;
  let raf = 0;
  let reduced = false;
  let listeningScroll = false;
  let media: MediaQueryList | null = null;
  // Screen recording (every laptop): plays from the start threshold on while the hero is on
  // screen; reduced motion keeps its first frame (the poster).
  let video: HTMLVideoElement | null = null;
  let heroVisible = true;

  const threshold = () => props.startThreshold ?? 0.08;

  function fireStart() {
    if (started) return;
    started = true;
    syncVideo();
    props.onStart?.();
    root()?.dispatchEvent(new CustomEvent("hero:start", { bubbles: true }));
  }

  function syncVideo() {
    if (!video) return;
    const play = started && !reduced && heroVisible;
    if (play && video.paused) {
      video.preload = "auto";
      void video.play().catch(() => {});
    } else if (!play && !video.paused) {
      video.pause();
    }
  }

  function transformCss(t: ElementTransform, divisor = 1): string {
    const tx = t.tx / divisor;
    const ty = t.ty / divisor;
    if (tx === 0 && ty === 0 && t.scale === 1) return "";
    return `translate3d(${tx}px, ${ty}px, 0) scale(${t.scale})`;
  }

  function applyZoom(os: PlatformId) {
    if (!laptopEl || !copyEl || reduced) return;
    const frame = heroFrame(
      progress,
      {
        viewport: { width: metrics.width, height: metrics.height },
        laptop: metrics.laptop,
        bottomInset: metrics.bottomInset,
      },
      screenRects[os],
    );
    // The laptop sits inside stageInner, whose width scale multiplies child translations.
    const base = metrics.stageScale || 1;
    laptopEl.style.transform = transformCss(frame.laptop, base);
    copyEl.style.transform = frame.copy.y === 0 ? "" : `translateY(${frame.copy.y}px)`;
    copyEl.style.opacity = frame.copy.opacity === 1 ? "" : String(frame.copy.opacity);
    // Hint only while the pinned stage is moving; at rest the browser re-rasterises sharp.
    // The copy keeps a permanent layer instead (CSS `.copy`), see there.
    laptopEl.style.willChange = progress > 0 && progress < 1 ? "transform" : "";
  }

  function syncMetrics() {
    const r = root();
    if (!r || !wrapEl || !laptopEl) return;
    const width = window.innerWidth;
    const stageScale = Math.min(1, width / 1200);
    if (stageInner) stageInner.style.transform = `scale(${stageScale})`;
    // Measure natural layout with transforms cleared (only on mount/resize).
    const laptopTransform = laptopEl.style.transform;
    laptopEl.style.transform = "none";
    const rootRect = r.getBoundingClientRect();
    const laptopRect = laptopEl.getBoundingClientRect();
    laptopEl.style.transform = laptopTransform;
    metrics = {
      width,
      height: window.innerHeight,
      pinStart: wrapEl.getBoundingClientRect().top + window.scrollY,
      distance: Math.max(1, wrapEl.offsetHeight - r.offsetHeight),
      heroHeight: r.offsetHeight,
      stageScale,
      laptop: {
        x: laptopRect.left - rootRect.left,
        y: laptopRect.top - rootRect.top,
        width: laptopRect.width,
        height: laptopRect.height,
      },
      // The sticky bar covers its height plus its `bottom` gap at the foot of the viewport.
      bottomInset: barEl.offsetHeight + (parseFloat(getComputedStyle(barEl).bottom) || 0),
    };
  }

  function tick() {
    raf = 0;
    const r = root();
    if (!r || reduced) return;
    progress = progressFromScroll(window.scrollY, metrics.pinStart, metrics.distance);
    applyZoom(currentOs ?? "mac");
    if (progress >= threshold()) fireStart();
  }

  function onScroll() {
    if (raf) return;
    raf = requestAnimationFrame(tick);
  }

  function onResize() {
    syncMetrics();
    if (reduced) return;
    progress = progressFromScroll(window.scrollY, metrics.pinStart, metrics.distance);
    applyZoom(currentOs ?? "mac");
  }

  function applyOs(os: PlatformId) {
    const r = root();
    if (!r) return;
    r.dataset.os = os;
    const rect = screenRects[os];
    r.style.setProperty("--hero-screen-left", `${rect.left}px`);
    r.style.setProperty("--hero-screen-top", `${rect.top}px`);
    r.style.setProperty("--hero-screen-width", `${rect.width}px`);
    r.style.setProperty("--hero-screen-height", `${rect.height}px`);
    for (const id of platformOrder) {
      const el = r.querySelector<HTMLElement>(`[data-laptop="${id}"]`);
      if (!el) continue;
      el.style.visibility = id === os ? "visible" : "hidden";
      el.style.zIndex = id === os ? "2" : "0";
      el.style.transform = "";
    }
  }

  function setupMotion() {
    const r = root();
    if (!r || !laptopEl || !copyEl) return;
    syncMetrics();
    if (reduced) {
      if (listeningScroll) {
        window.removeEventListener("scroll", onScroll);
        listeningScroll = false;
      }
      if (raf) {
        cancelAnimationFrame(raf);
        raf = 0;
      }
      laptopEl.style.transform = "";
      copyEl.style.transform = "";
      copyEl.style.opacity = "";
      laptopEl.style.willChange = "";
      progress = 0;
      return;
    }
    if (!listeningScroll) {
      window.addEventListener("scroll", onScroll, { passive: true });
      listeningScroll = true;
    }
    progress = progressFromScroll(window.scrollY, metrics.pinStart, metrics.distance);
    applyZoom(currentOs ?? "mac");
    if (progress >= threshold()) fireStart();
  }

  createEffect(() => {
    const r = root();
    const os = platform();
    if (!r) return;
    applyOs(os);
    currentOs = os;
    applyZoom(os);
  });

  onMount(() => {
    // The island is the scroll wrapper's last child (sticky bar), after the pinned hero.
    wrapEl = barEl.closest<HTMLElement>("[data-hero-scroll]");
    const r = wrapEl?.querySelector<HTMLElement>("[data-section='hero']");
    if (!r) return;
    initPlatform();
    laptopEl = r.querySelector<HTMLElement>("[data-hero-laptop]");
    copyEl = r.querySelector<HTMLElement>("[data-hero-copy]");
    stageInner = r.querySelector<HTMLElement>("[data-hero-stage-inner]");
    video = r.querySelector<HTMLVideoElement>("[data-hero-video]");
    const visibility = new IntersectionObserver(([entry]) => {
      heroVisible = entry?.isIntersecting ?? true;
      syncVideo();
    });
    visibility.observe(r);
    media = window.matchMedia("(prefers-reduced-motion: reduce)");
    const narrow = window.matchMedia("(max-width: 734px)");
    reduced = media.matches || narrow.matches;
    const onReducedChange = () => {
      reduced = media?.matches || narrow.matches;
      applyOs(currentOs ?? "mac");
      if (reduced) {
        progress = 0;
      }
      setupMotion();
      syncVideo();
    };
    media.addEventListener?.("change", onReducedChange);
    narrow.addEventListener?.("change", onReducedChange);
    window.addEventListener("resize", onResize);
    setRoot(r);
    setupMotion();
    r.dataset.heroReady = "true";
    onCleanup(() => {
      window.removeEventListener("scroll", onScroll);
      window.removeEventListener("resize", onResize);
      media?.removeEventListener?.("change", onReducedChange);
      narrow.removeEventListener?.("change", onReducedChange);
      if (raf) cancelAnimationFrame(raf);
      visibility.disconnect();
      video?.pause();
    });
  });

  const p = () => platforms[platform()];
  const specs = () => {
    if (platform() === "mac") {
      const major = product.macosMinimum.split(".")[0];
      return `macOS ${major} or later · ${product.macArch}`;
    }
    return `${p().label} — ${p().status}`;
  };

  return (
    <div class={styles.bar} ref={barEl} data-hero-bar>
      <div class={styles.barCopy}>
        <div class={styles.barLine1}>Free forever. {product.license}.</div>
        <div class={styles.barLine2}>{specs()}</div>
      </div>
      <a class={styles.barButton} href={p().href} data-platform={p().id}>
        <Switch
          fallback={
            <svg width="13" height="15" viewBox="0 0 24 24" aria-hidden="true">
              <path
                d="M12.152 6.896c-.948 0-2.415-1.078-3.96-1.04-2.04.027-3.91 1.183-4.961 3.014-2.117 3.675-.546 9.103 1.519 12.09 1.013 1.454 2.208 3.09 3.792 3.039 1.52-.065 2.09-.987 3.935-.987 1.831 0 2.35.987 3.96.948 1.637-.026 2.676-1.48 3.676-2.948 1.156-1.688 1.636-3.325 1.662-3.415-.039-.013-3.182-1.221-3.22-4.857-.026-3.04 2.48-4.494 2.597-4.559-1.429-2.09-3.623-2.324-4.39-2.376-2-.156-3.675 1.09-4.61 1.09zM15.53 3.83c.843-1.012 1.4-2.427 1.245-3.83-1.207.052-2.662.805-3.532 1.818-.78.896-1.454 2.338-1.273 3.714 1.338.104 2.715-.688 3.559-1.701"
                fill="#FFFFFF"
              />
            </svg>
          }
        >
          <Match when={platform() === "windows"}>
            <svg width="12" height="12" viewBox="0 0 24 24" aria-hidden="true">
              <path d="M0 0h11.2v11.2H0zM12.8 0H24v11.2H12.8zM0 12.8h11.2V24H0zM12.8 12.8H24V24H12.8z" fill="#FFFFFF" />
            </svg>
          </Match>
          <Match when={platform() === "linux"}>
            <svg width="13" height="15" viewBox="0 0 24 24" aria-hidden="true">
              <path
                fill-rule="evenodd"
                d="M12 1c-2.7 0-4.3 2.1-4.3 5 0 1.5.3 2.5-.7 4.1C5.7 12.3 4.3 14.6 4.3 17c0 .9.2 1.7.5 2.3-1 .4-1.7 1-1.7 1.8C3.1 22.4 5 23 6.8 23c1.1 0 2-.3 2.6-.8.8.2 1.7.3 2.6.3s1.8-.1 2.6-.3c.6.5 1.5.8 2.6.8 1.8 0 3.7-.6 3.7-1.9 0-.8-.7-1.4-1.7-1.8.3-.6.5-1.4.5-2.3 0-2.4-1.4-4.7-2.7-6.9-1-1.6-.7-2.6-.7-4.1 0-2.9-1.6-5-4.3-5zm0 10.3c-2.1 0-3.6 2.2-3.6 5.1 0 2.2 1.5 3.6 3.6 3.6s3.6-1.4 3.6-3.6c0-2.9-1.5-5.1-3.6-5.1zM10.3 5.2a1 1.3 0 1 0 0 2.6 1 1.3 0 1 0 0-2.6zm3.4 0a1 1.3 0 1 0 0 2.6 1 1.3 0 1 0 0-2.6z"
                fill="#FFFFFF"
              />
            </svg>
          </Match>
        </Switch>
        <span>{p().cta}</span>
      </a>
    </div>
  );
}

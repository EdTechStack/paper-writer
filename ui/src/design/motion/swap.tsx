/**
 * Keyed cross-fade (Issue 5b A1, A2, C1, C3, C9). When `key` changes, the old
 * children stay on screen as an absolutely positioned copy (no pointer events,
 * `aria-hidden`) and fade out on top while the new children mount and are
 * interactive at once, entering from the `from` hint.
 *
 *   <Swap key={pane()} from={{ x: dir() * 12 }}>{(p) => <Pane id={p as PaneId} />}</Swap>
 *
 * The current children render unwrapped, so the component changes no layout at
 * rest. First render does not animate; reduced motion fades opacity only;
 * instant mode swaps at once with no ghost.
 */
import { createComputed, createRoot, createSignal, getOwner, on, onCleanup, Show, type JSX } from "solid-js";
import { animate, fade, instantMotion, move, reducedMotion, REDUCED, type Keyframes, type SpringName } from "./core";
import { zoomTo } from "./zoom";

/** Entrance offset in CSS px (moves to 0). */
export type Hint = { x?: number; y?: number };

/**
 * Per-transition options (Issue 5b A1–A3). `zoomFrom` scales the new content up
 * from a source rect (A3 drill-in) without fading it; `zoomTo` shrinks the
 * leaving copy into a source rect (A3 Back). The ghost keeps fading on top.
 */
export type SwapTransition = {
  /** Slide hint; a function is read when the new view enters (after it mounted). */
  from?: Hint | (() => Hint | undefined);
  zoomFrom?: DOMRect;
  zoomTo?: DOMRect;
};

/** One rendered view, owned by its own root so Swap decides when it is disposed. */
type Entry = { view: JSX.Element; dispose: () => void };

/** Put the transform origin on `rect`'s centre, in the element's own coordinates. */
function placeOrigin(el: HTMLElement, rect: DOMRect) {
  const own = el.getBoundingClientRect();
  el.style.transformOrigin = `${rect.left + rect.width / 2 - own.left}px ${rect.top + rect.height / 2 - own.top}px`;
}

/**
 * Copy the rendered view so it can fade out in place, and append the copy to
 * `parent`. Canvases lose their bitmap on `cloneNode`, so current pixels are
 * copied; inner scrollers keep their offset (set after attaching, since a
 * detached element ignores `scrollTop`). Ids are dropped so selectors and
 * labels keep pointing at the live view.
 */
function cloneView(source: HTMLElement, parent: HTMLElement): HTMLElement {
  const ghost = document.createElement("div");
  ghost.style.position = "absolute";
  ghost.style.inset = "0";
  ghost.style.pointerEvents = "none";
  ghost.style.zIndex = "1";
  ghost.setAttribute("aria-hidden", "true");
  ghost.inert = true;
  const originals = source.querySelectorAll<HTMLElement>("*");
  for (const node of Array.from(source.childNodes)) ghost.appendChild(node.cloneNode(true));
  parent.appendChild(ghost);
  const copies = ghost.querySelectorAll<HTMLElement>("*");
  const n = Math.min(originals.length, copies.length);
  for (let i = 0; i < n; i++) {
    const from = originals[i]!;
    const to = copies[i]!;
    to.removeAttribute("id");
    if (from.scrollTop) to.scrollTop = from.scrollTop;
    if (from.scrollLeft) to.scrollLeft = from.scrollLeft;
    if (from instanceof HTMLCanvasElement && to instanceof HTMLCanvasElement) {
      try {
        to.getContext("2d")?.drawImage(from, 0, 0);
      } catch {
        // WebGL or tainted canvas: leave the copy empty.
      }
    }
  }
  return ghost;
}

export function Swap(props: {
  key: unknown;
  from?: Hint | ((prevKey: unknown, nextKey: unknown) => Hint | undefined);
  /**
   * `false`: no fading copy of the old content. Use it where the old and new
   * content differ completely (route views, toolbar titles): a copy on top
   * would show the old text over a still-loading view, and jump when the
   * layout changes (e.g. a view that hides the toolbar).
   */
  ghost?: boolean;
  /**
   * `false` (with `ghost={false}`): the new content shows at full opacity at
   * once and only moves by the hint. Fastest feel for tab switches: nothing
   * stands between the click and the content.
   */
  fadeIn?: boolean;
  /** Spring for the hint slide / zoom (default `default`). */
  spring?: SpringName;
  /** Leave duration for the ghost (`fade.fast` by default; use `base` for a calm cross-fade). */
  fade?: keyof typeof fade;
  /** Per-transition override; `zoomFrom`/`zoomTo` win over `from` (A3). */
  transition?: (prevKey: unknown, nextKey: unknown) => SwapTransition | undefined;
  class?: string;
  /** The wrapper element (e.g. to animate a fresh mount from outside). */
  ref?: (el: HTMLDivElement) => void;
  /**
   * Builds the view for one key. Render from the `key` argument, not from the
   * signal behind `props.key`: the leaving view stays alive for a tick, and if
   * it read the live signal it would build the next view a second time.
   */
  children: (key: unknown) => JSX.Element;
}): JSX.Element {
  let root!: HTMLDivElement;
  let ghost: HTMLElement | undefined;
  let rootRelative = false;
  let first = true;
  const [current, setCurrent] = createSignal<Entry | undefined>(undefined, { equals: false });
  // Each view lives in its own root (keeping this component's context), built
  // at the moment its key starts. If the render effect owned it, Solid would
  // dispose the live view whenever the effect re-ran, and the leaving view's
  // cleanups (e.g. an editor's destroy) would run before it was cloned.
  const owner = getOwner();
  let live: Entry | undefined;
  const makeEntry = (): Entry => {
    const entry = createRoot((dispose) => ({ view: props.children(props.key), dispose }), owner);
    const old = live;
    live = entry;
    // The old view is cloned (or not needed) by now; tear it down after the swap.
    if (old) queueMicrotask(() => old.dispose());
    return entry;
  };
  const dropGhost = () => {
    ghost?.remove();
    ghost = undefined;
    if (rootRelative) {
      root.style.position = "";
      rootRelative = false;
    }
  };

  const hintFor = (prevKey: unknown, nextKey: unknown): Hint | undefined =>
    typeof props.from === "function" ? props.from(prevKey, nextKey) : props.from;

  // With a ghost on top, the new view stays fully opaque underneath and only
  // the ghost fades: a true cross-dissolve. Fading both at once let the window
  // background show through mid-way (a visible brightness dip, "flicker").
  // Without a ghost (empty before) the new view fades in itself.
  // Uncovered entrance (no ghost on top): a quick fade, so the gap is short.
  const fadeIn = (el: HTMLElement) => {
    if (props.fadeIn === false) return;
    el.style.opacity = "0";
    animate(el, { opacity: [0, 1] }, reducedMotion() ? REDUCED : fade.fast);
  };

  const enter = (transition: SwapTransition | undefined, covered: boolean) => {
    if (!root) return;
    const hint = typeof transition?.from === "function" ? transition.from() : transition?.from;
    const slide: Keyframes = { x: [hint?.x ?? 0, 0], y: [hint?.y ?? 0, 0] };
    for (const el of Array.from(root.children) as HTMLElement[]) {
      if (el === ghost) continue;
      // A3 drill-in: grow the new view out of the clicked row.
      if (transition?.zoomFrom) {
        placeOrigin(el, transition.zoomFrom);
        if (!reducedMotion()) move(el, { scale: [0.96, 1] }, props.spring ?? "default");
        if (!covered) fadeIn(el);
        continue;
      }
      if (hint && !reducedMotion()) move(el, slide, props.spring ?? "default");
      if (!covered) fadeIn(el);
    }
  };

  // A pure computation, so it runs before every render effect (the children's
  // DOM updates included) when the key changes: the ghost still shows the old
  // values. The views live in their own roots, so this never disposes them.
  createComputed(
    on(
      () => props.key,
      (key, prevKey) => {
        if (first) {
          first = false;
          setCurrent(makeEntry());
          return;
        }
        // A parent re-render can re-run this with the same key; the live view
        // (own root) keeps updating by itself, so there is nothing to swap.
        if (Object.is(key, prevKey)) return;
        if (instantMotion()) {
          dropGhost();
          setCurrent(makeEntry());
          return;
        }
        const transition = props.transition?.(prevKey, key);
        const hint = transition ? transition.from : hintFor(prevKey, key);
        // `ghost={false}`: the old content leaves at once (no copy on top). A
        // zoom back into a row still needs the copy to shrink.
        const wantGhost = props.ghost !== false || !!transition?.zoomTo;
        if (!wantGhost) dropGhost();
        if (wantGhost && root?.childNodes.length) {
          // Capture the old view before <Show keyed> replaces it, then fade the
          // copy out on top. A second change mid-flight drops the older ghost.
          dropGhost();
          if (getComputedStyle(root).position === "static") {
            root.style.position = "relative";
            rootRelative = true;
          }
          const copy = cloneView(root, root);
          ghost = copy;
          const out = transition?.zoomTo
            ? zoomTo(copy, transition.zoomTo)
            : reducedMotion()
              ? animate(copy, { opacity: 0 }, REDUCED)
              : animate(copy, { opacity: 0 }, fade[props.fade ?? "fast"]);
          const finish = () => {
            if (ghost === copy) dropGhost();
          };
          out.finished.then(finish, finish);
        }
        setCurrent(makeEntry());
        const covered = ghost !== undefined;
        queueMicrotask(() => enter({ ...transition, from: hint }, covered));
      },
    ),
  );

  onCleanup(() => {
    ghost?.remove();
    ghost = undefined;
    live?.dispose();
    live = undefined;
  });

  return (
    <div
      ref={(el) => {
        root = el;
        props.ref?.(el);
      }}
      class={props.class}
    >
      <Show when={current()} keyed>
        {(entry: Entry) => entry.view}
      </Show>
    </div>
  );
}

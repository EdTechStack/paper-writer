/**
 * Liquid-glass sheets for the four feature tiles (boards a2VDX, a2VFO, a2VHD, a2VJ2).
 * A single native modal <dialog> owns focus trapping, Escape and the top layer; the
 * sheet grows out of the tile's rectangle with the app's spring and closes in reverse.
 * Screenshot markup lives in inert <template> blocks and is cloned in on first open, so
 * images load lazily on first open.
 */
import { animate, type AnimationPlaybackControls } from "motion";
import { onCleanup, onMount } from "solid-js";
import {
  consumePendingTileSheet,
  onTileSheetRequest,
  scrollToSection,
} from "~/lib/page-events";
import { createSheetController, isBackdropClick, isSheetId, parseSheetQuery, type SheetId } from "./logic";

/** Same spring as `spring.sheet` in ui/src/design/motion/core.ts. */
const SPRING_SHEET = { type: "spring", bounce: 0, duration: 0.42 } as const;
/** Same fade as `fade.base` in ui/src/design/motion/core.ts. */
const FADE_BASE = { duration: 0.2, ease: "easeOut" } as const;

type Box = { left: number; top: number; width: number; height: number };

function reducedMotion(): boolean {
  return typeof window !== "undefined" && window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;
}

function boxOf(rect: DOMRect): Box {
  return { left: rect.left, top: rect.top, width: rect.width, height: rect.height };
}

/** Run once the smooth scroll has started and settled (or after a fallback timeout). */
function whenScrollSettled(callback: () => void, timeoutMs = 1400) {
  const start = performance.now();
  let lastY = window.scrollY;
  let stable = 0;
  let moved = false;
  const tick = () => {
    const y = window.scrollY;
    if (Math.abs(y - lastY) > 0.5) {
      moved = true;
      stable = 0;
    } else {
      stable += 1;
    }
    lastY = y;
    if ((moved && stable >= 3) || performance.now() - start > timeoutMs) callback();
    else requestAnimationFrame(tick);
  };
  requestAnimationFrame(tick);
}

/** Transform that maps the panel rect onto the tile rect (both in viewport px). */
function fromTile(tile: Box, panel: Box) {
  const dx = tile.left + tile.width / 2 - (panel.left + panel.width / 2);
  const dy = tile.top + tile.height / 2 - (panel.top + panel.height / 2);
  return {
    dx,
    dy,
    scaleX: tile.width / panel.width,
    scaleY: tile.height / panel.height,
  };
}

export default function TileSheets() {
  let dialog!: HTMLDialogElement;
  let panelHost!: HTMLDivElement;
  let dim!: HTMLDivElement;

  const panels = new Map<SheetId, HTMLElement>();
  const controller = createSheetController();
  let closing = false;
  let openControls: AnimationPlaybackControls | null = null;
  let dimControls: AnimationPlaybackControls | null = null;
  let activePanelRect: Box | null = null;
  let restoreOverflow = "";

  function sheetPanel(): HTMLElement | null {
    return panelHost.querySelector<HTMLElement>("[data-sheet-panel]");
  }

  function openSheet(id: SheetId, trigger: HTMLElement | null, opts: { instant?: boolean } = {}) {
    if (!controller.open(id, trigger)) return;
    let node = panels.get(id);
    if (!node) {
      const template = document.querySelector<HTMLTemplateElement>(`template[data-sheet-template="${id}"]`);
      if (!template) {
        controller.close();
        return;
      }
      const fragment = template.content.cloneNode(true) as DocumentFragment;
      const first = fragment.firstElementChild;
      if (!(first instanceof HTMLElement)) {
        controller.close();
        return;
      }
      node = first;
      panels.set(id, node);
    }

    panelHost.replaceChildren(node);
    node.style.cssText = "";

    if (!dialog.open) {
      restoreOverflow = document.documentElement.style.overflow;
      document.documentElement.style.overflow = "hidden";
      dialog.showModal();
    }

    const panelRect = boxOf(node.getBoundingClientRect());
    activePanelRect = panelRect;
    // Focus the panel itself (no ring); Tab then reaches the close button.
    node.focus({ preventScroll: true });

    const instant = opts.instant || reducedMotion();
    const tileRect = trigger?.getBoundingClientRect();
    if (instant || !tileRect || panelRect.width === 0 || panelRect.height === 0) {
      dim.style.opacity = "1";
      return;
    }

    const tile = boxOf(tileRect);
    const { dx, dy, scaleX, scaleY } = fromTile(tile, panelRect);
    // Start hidden, then let Motion drive the transform from the tile's rect.
    node.style.opacity = "0";
    node.style.transform = `translate(${dx}px, ${dy}px) scale(${scaleX}, ${scaleY})`;
    dim.style.opacity = "0";
    dimControls = animate(dim, { opacity: 1 }, FADE_BASE);
    openControls = animate(
      node,
      {
        opacity: [0, 1],
        x: [dx, 0],
        y: [dy, 0],
        scaleX: [scaleX, 1],
        scaleY: [scaleY, 1],
      },
      SPRING_SHEET,
    );
  }

  function closeSheet() {
    if (controller.active === null || closing || !dialog.open) return;
    closing = true;
    const node = sheetPanel();
    const trigger = controller.trigger as HTMLElement | null;
    const finish = () => {
      closing = false;
      openControls = null;
      dimControls = null;
      activePanelRect = null;
      dim.style.opacity = "0";
      panelHost.replaceChildren();
      if (dialog.open) dialog.close();
      if (restoreOverflow !== "" || document.documentElement.style.overflow === "hidden") {
        document.documentElement.style.overflow = restoreOverflow;
      }
      restoreOverflow = "";
      controller.close();
    };

    openControls?.stop();
    openControls = null;
    dimControls?.stop();
    dimControls = null;
    // Reduced motion (or no panel): close synchronously without any overlay left behind.
    if (!node || reducedMotion()) {
      finish();
      return;
    }
    const tileRect = trigger?.getBoundingClientRect();
    const panelRect = activePanelRect ?? boxOf(node.getBoundingClientRect());
    if (!tileRect) {
      finish();
      return;
    }
    const tile = boxOf(tileRect);
    const { dx, dy, scaleX, scaleY } = fromTile(tile, panelRect);
    let settled = false;
    let transformControls: AnimationPlaybackControls | null = null;
    const settle = () => {
      if (settled) return;
      settled = true;
      transformControls?.stop();
      finish();
    };
    // Panel slides back to its tile with the spring while panel + dim fade together.
    // The dialog closes the moment the fade ends (panel invisible), so its backdrop
    // blur/saturation and dim layer are removed in the same frame.
    transformControls = animate(node, { x: dx, y: dy, scaleX, scaleY }, SPRING_SHEET);
    const fadeOut = animate(node, { opacity: 0 }, FADE_BASE);
    animate(dim, { opacity: 0 }, FADE_BASE);
    fadeOut.finished.then(settle, settle);
  }

  onMount(() => {
    const onCancel = (event: Event) => {
      event.preventDefault();
      closeSheet();
    };
    const onClick = (event: MouseEvent) => {
      const target = event.target;
      if (target instanceof Element && target.closest("[data-sheet-close]")) {
        event.preventDefault();
        closeSheet();
        return;
      }
      if (isBackdropClick(target, dialog)) closeSheet();
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Tab" || !dialog.open) return;
      const focusables = Array.from(
        dialog.querySelectorAll<HTMLElement>(
          'a[href], button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])',
        ),
      ).filter((el) => el.getClientRects().length > 0);
      if (focusables.length === 0) {
        event.preventDefault();
        return;
      }
      const first = focusables[0]!;
      const last = focusables[focusables.length - 1]!;
      const active = document.activeElement as HTMLElement | null;
      const panel = sheetPanel();
      if (!active || !dialog.contains(active)) {
        event.preventDefault();
        first.focus();
        return;
      }
      const inside = focusables.includes(active);
      if (event.shiftKey) {
        if (!inside || active === first || active === panel) {
          event.preventDefault();
          last.focus();
        }
      } else if (!inside || active === last || active === panel) {
        event.preventDefault();
        first.focus();
      }
    };
    dialog.addEventListener("cancel", onCancel);
    dialog.addEventListener("click", onClick);
    dialog.addEventListener("keydown", onKeyDown);

    const triggers = Array.from(document.querySelectorAll<HTMLElement>("[data-sheet]"));
    const onTrigger = (event: MouseEvent) => {
      const button = event.currentTarget as HTMLElement;
      const id = button.dataset.sheet;
      if (isSheetId(id)) openSheet(id, button);
    };
    for (const button of triggers) button.addEventListener("click", onTrigger);

    const triggerFor = (id: SheetId) => document.querySelector<HTMLElement>(`[data-sheet="${id}"]`);
    const openRequested = (id: SheetId) => {
      if (controller.active !== null || dialog.open) return;
      const section = document.querySelector<HTMLElement>('[data-section="features"]');
      if (!section) {
        openSheet(id, triggerFor(id));
        return;
      }
      if (reducedMotion()) {
        scrollToSection("features", false);
        openSheet(id, triggerFor(id));
        return;
      }
      const maxTop = Math.max(0, document.documentElement.scrollHeight - window.innerHeight);
      const top = Math.min(Math.max(0, section.getBoundingClientRect().top + window.scrollY), maxTop);
      if (Math.abs(window.scrollY - top) <= 2) {
        openSheet(id, triggerFor(id));
        return;
      }
      scrollToSection("features", true);
      whenScrollSettled(() => openSheet(id, triggerFor(id)));
    };

    const offTileRequest = onTileSheetRequest((id) => {
      consumePendingTileSheet();
      openRequested(id);
    });

    // Deep link: `?sheet=research|notes|writing|history` scrolls to the tiles and
    // opens the sheet with the normal animation.
    const requested = parseSheetQuery(window.location.search);
    if (requested) {
      const section = document.querySelector<HTMLElement>('[data-section="features"]');
      if (section) {
        const top = section.getBoundingClientRect().top + window.scrollY;
        window.scrollTo({ top, behavior: "instant" as ScrollBehavior });
      }
      openSheet(requested, triggerFor(requested));
    } else {
      const pending = consumePendingTileSheet();
      if (pending) openRequested(pending);
    }

    onCleanup(() => {
      dialog.removeEventListener("cancel", onCancel);
      dialog.removeEventListener("click", onClick);
      dialog.removeEventListener("keydown", onKeyDown);
      offTileRequest();
      for (const button of triggers) button.removeEventListener("click", onTrigger);
      openControls?.stop();
      dimControls?.stop();
      if (dialog.open) dialog.close();
      if (restoreOverflow !== "" || document.documentElement.style.overflow === "hidden") {
        document.documentElement.style.overflow = restoreOverflow;
      }
    });
  });

  return (
    <>
      {/* Visible anchor for Astro's client:visible observer (it watches the island's children,
          and the dialog itself is display:none until opened). */}
      <span class="tile-sheet-anchor" aria-hidden="true" />
      <dialog class="tile-sheet" ref={dialog} aria-modal="true" aria-labelledby="tile-sheet-title">
        <div class="tile-sheet-dim" ref={dim} data-sheet-dim aria-hidden="true" />
        <div class="tile-sheet-host" ref={panelHost} />
      </dialog>
    </>
  );
}

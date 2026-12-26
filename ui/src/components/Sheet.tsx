import { createEffect, createSignal, onCleanup, Show, type JSX } from "solid-js";
import { Portal } from "solid-js/web";
import { animate, enterSheet, exitSheet, move } from "~/design/motion";
import { focusables, trapFocus } from "./lib/focus";
import { createPresence } from "./lib/presence";
import { WindowDragStrip } from "./WindowDragStrip";
import { createId, cx, overlayRoot } from "./lib/overlay";
import s from "./Sheet.module.css";

/** Open sheets in z-order: A10 scales/dims every sheet that another one covers. */
const [sheetStack, setSheetStack] = createSignal<string[]>([]);

export type SheetProps = {
  open: boolean;
  /** Esc, Cancel. */
  onClose: () => void;
  /** ⌘↩ (e.g. "Create"). */
  onConfirm?: () => void;
  /** 680 (New project / Add paper), 560 (Export), 460 (Restore). */
  width?: number;
  /** Accessible name (or `labelledBy`). */
  label?: string;
  labelledBy?: string;
  /** `solid` white sheet (00C) · `glass` palette material (00F). */
  material?: "solid" | "glass";
  /** `default` `--c-scrim` (00C) · `light` `--c-scrim-light` (00F, 10A). */
  scrim?: "default" | "light";
  /** Distance from the top of the window (default `--sheet-top` ≈ 15%). */
  top?: string;
  /** Close when the scrim is clicked (macOS sheets don't by default). */
  closeOnScrim?: boolean;
  class?: string;
  children: JSX.Element;
};

/**
 * Modal sheet (overview §7.5, Issue 1 §2.2): the scrim covers the whole window
 * including the sidebar, the sheet sits ≈15% from the top, enters with
 * `spring.sheet` (scale .96→1, y 8→0, opacity; scrim fades 200 ms) and exits
 * the same way. Esc closes, ⌘↩ confirms, focus is trapped while open.
 */
export function Sheet(props: SheetProps) {
  let sheet!: HTMLDivElement;
  let scrim!: HTMLDivElement;
  let release: (() => void) | undefined;

  const presence = createPresence(() => props.open, {
    enter: (layer) => {
      layer.style.opacity = "1";
      if (document.documentElement.dataset.snapshot) {
        // Static design frame: the sheet is opened by the deep link, not the
        // keyboard, so it must not paint the container's focus ring.
        sheet.blur();
      } else {
        release = trapFocus(sheet);
        // The sheet content mounts in the same frame; if the container got focus
        // first, hand it to the first control so no ring frames the whole sheet.
        const firstControl = () => {
          if (document.activeElement !== sheet) return;
          const first = sheet.querySelector<HTMLElement>("[data-autofocus]") ?? focusables(sheet)[0];
          first?.focus({ preventScroll: true });
        };
        queueMicrotask(firstControl);
        requestAnimationFrame(firstControl);
      }
      return enterSheet(sheet, scrim);
    },
    exit: () => {
      release?.();
      release = undefined;
      return exitSheet(sheet, scrim);
    },
    reenter: (layer) => {
      layer.style.opacity = "1";
      release = trapFocus(sheet);
      animate(scrim, { opacity: 1 }, { duration: 0.2, ease: "easeOut" });
      return move(sheet, { opacity: 1, scale: 1, y: 0 }, "sheet");
    },
  });
  onCleanup(() => release?.());

  // A10: a sheet opened from inside another sheet. The parent (any mounted
  // sheet below the top one) scales to 0.98 and dims; closing the top returns it.
  const id = createId("sheet");
  let lastCovered: boolean | undefined;
  createEffect(() => {
    if (presence.mounted()) {
      setSheetStack((list) => (list.includes(id) ? list : [...list, id]));
    } else {
      setSheetStack((list) => list.filter((entry) => entry !== id));
    }
  });
  createEffect(() => {
    // Never animate an exiting sheet: a sheet opening on top would interrupt the
    // exit, whose `finished` then never settles, and the layer would stay forever.
    if (!presence.mounted() || presence.exiting() || !sheet) {
      lastCovered = undefined;
      return;
    }
    const list = sheetStack();
    const covered = list.indexOf(id) >= 0 && list.indexOf(id) < list.length - 1;
    if (lastCovered === undefined) {
      lastCovered = covered;
      if (covered) move(sheet, { scale: 0.98, opacity: 0.82 }, "default");
      return;
    }
    if (covered === lastCovered) return;
    lastCovered = covered;
    move(sheet, covered ? { scale: 0.98, opacity: 0.82 } : { scale: 1, opacity: 1 }, "default");
  });

  createEffect(() => {
    if (!props.open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        props.onClose();
      } else if (e.key === "Enter" && (e.metaKey || e.ctrlKey) && props.onConfirm) {
        e.preventDefault();
        e.stopPropagation();
        props.onConfirm();
      }
    };
    document.addEventListener("keydown", onKey);
    onCleanup(() => document.removeEventListener("keydown", onKey));
  });

  return (
    <Show when={presence.mounted()}>
      <Portal mount={overlayRoot()}>
        <div
          ref={presence.ref}
          class={s.layer}
          data-overlay-layer
          style={{ "padding-top": props.top ?? "var(--sheet-top)" }}
        >
          <div
            ref={scrim}
            class={cx(s.scrim, props.scrim === "light" && s.scrimLight)}
            onClick={() => props.closeOnScrim && props.onClose()}
          >
            <WindowDragStrip />
          </div>
          <div
            ref={sheet}
            role="dialog"
            aria-modal="true"
            aria-label={props.label}
            aria-labelledby={props.labelledBy}
            class={cx(s.sheet, props.material === "glass" && s.glass, props.class)}
            style={{ width: `${props.width ?? 680}px` }}
          >
            {props.children}
          </div>
        </div>
      </Portal>
    </Show>
  );
}

/** Subtle first-view entrance for the tech cells: rise + fade, spring from the app.
 *  Also tracks the pointer inside each cell for the edge-light hover effect. */
import { animate } from "motion";
import { onCleanup, onMount, type JSX } from "solid-js";
import { edgePoint } from "./edge";

/** Same numbers as `spring.snappy` in ui/src/design/motion/core.ts. */
const SPRING = { type: "spring", bounce: 0, duration: 0.25 } as const;

export default function TechReveal(props: { children?: JSX.Element }) {
  let root!: HTMLDivElement;

  onMount(() => {
    const onPointerMove = (event: PointerEvent) => {
      if (event.pointerType === "touch") return;
      const target = event.target;
      if (!(target instanceof Element)) return;
      const cell = target.closest<HTMLElement>("[data-tech-cell]");
      if (!cell || !root.contains(cell)) return;
      const point = edgePoint(cell.getBoundingClientRect(), event.clientX, event.clientY);
      cell.style.setProperty("--light-x", `${point.x}px`);
      cell.style.setProperty("--light-y", `${point.y}px`);
    };
    root.addEventListener("pointermove", onPointerMove, { passive: true });

    let controls: ReturnType<typeof animate>[] = [];
    if (!window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
      const cells = Array.from(root.querySelectorAll<HTMLElement>("[data-tech-cell]"));
      controls = cells.map((cell) => {
        cell.style.transform = "translateY(14px)";
        cell.style.opacity = "0.6";
        return animate(cell, { y: [14, 0], opacity: [0.6, 1] }, SPRING);
      });
    }
    onCleanup(() => {
      root.removeEventListener("pointermove", onPointerMove);
      for (const c of controls) c.stop();
    });
  });

  return <div ref={root}>{props.children}</div>;
}

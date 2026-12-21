/**
 * Completion check (Issue 5b D3): the same filled green circle as
 * `CheckCircleFilled`, but its check stroke draws in (260 ms). Used by the
 * version-saved / restore-done / export-done toasts and the fresh export row.
 * At rest (instant mode) the stroke is already complete, so the glyph matches
 * the filled icon exactly.
 */
import type { JSX } from "solid-js";
import { drawCheck } from "~/design/motion";

export function DrawnCheck(props: { size?: number; color?: string }): JSX.Element {
  let path: SVGPathElement | undefined;
  return (
    <svg
      width={props.size ?? 28}
      height={props.size ?? 28}
      viewBox="0 0 28 28"
      aria-hidden="true"
      ref={() =>
        queueMicrotask(() => {
          if (path) drawCheck(path);
        })
      }
    >
      <circle cx="14" cy="14" r="14" fill={props.color ?? "var(--c-success)"} />
      <path
        ref={(el) => (path = el)}
        d="M8.6 14.3l3.6 3.5 7.2-7.6"
        fill="none"
        stroke="#fff"
        stroke-width="2"
        stroke-linecap="round"
        stroke-linejoin="round"
      />
    </svg>
  );
}

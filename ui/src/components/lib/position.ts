/**
 * Tiny anchor-positioning util (Issue 1 §2.2): place a floating box next to an
 * anchor, flip to the opposite side when it does not fit, shift along the cross
 * axis to stay inside the viewport with an 8 px margin, and report the anchor
 * point in the floating box's own coordinates (for `transform-origin`).
 */
export type Side = "top" | "bottom" | "left" | "right";
export type Align = "start" | "center" | "end";
export type Placement = Side | `${Side}-start` | `${Side}-end`;

export type Rect = { x: number; y: number; width: number; height: number };
export type Size = { width: number; height: number };

export type Position = {
  x: number;
  y: number;
  /** Final placement after flipping. */
  placement: Placement;
  /** Anchor point relative to the floating box (use as transform-origin). */
  origin: { x: number; y: number };
};

const OPPOSITE: Record<Side, Side> = { top: "bottom", bottom: "top", left: "right", right: "left" };

export function parsePlacement(p: Placement): { side: Side; align: Align } {
  const [side, align] = p.split("-") as [Side, Align | undefined];
  return { side, align: align ?? "center" };
}

const clamp = (v: number, lo: number, hi: number) => Math.min(Math.max(v, lo), Math.max(lo, hi));

function place(anchor: Rect, size: Size, side: Side, align: Align, offset: number) {
  const vertical = side === "top" || side === "bottom";
  let x: number;
  let y: number;
  if (vertical) {
    y = side === "bottom" ? anchor.y + anchor.height + offset : anchor.y - size.height - offset;
    x =
      align === "start"
        ? anchor.x
        : align === "end"
          ? anchor.x + anchor.width - size.width
          : anchor.x + anchor.width / 2 - size.width / 2;
  } else {
    x = side === "right" ? anchor.x + anchor.width + offset : anchor.x - size.width - offset;
    y =
      align === "start"
        ? anchor.y
        : align === "end"
          ? anchor.y + anchor.height - size.height
          : anchor.y + anchor.height / 2 - size.height / 2;
  }
  return { x, y };
}

/** Space available on `side` of the anchor inside the viewport (minus margin). */
function room(anchor: Rect, viewport: Size, side: Side, offset: number, margin: number) {
  switch (side) {
    case "bottom":
      return viewport.height - margin - (anchor.y + anchor.height + offset);
    case "top":
      return anchor.y - offset - margin;
    case "right":
      return viewport.width - margin - (anchor.x + anchor.width + offset);
    case "left":
      return anchor.x - offset - margin;
  }
}

export function computePosition(
  anchor: Rect,
  size: Size,
  viewport: Size,
  placement: Placement = "bottom-start",
  offset = 6,
  margin = 8,
): Position {
  const { side: preferred, align } = parsePlacement(placement);
  const need = (s: Side) => (s === "top" || s === "bottom" ? size.height : size.width);

  let side = preferred;
  if (room(anchor, viewport, preferred, offset, margin) < need(preferred)) {
    const other = OPPOSITE[preferred];
    if (room(anchor, viewport, other, offset, margin) > room(anchor, viewport, preferred, offset, margin)) side = other;
  }

  let { x, y } = place(anchor, size, side, align, offset);
  // Shift into the viewport on both axes (cross axis mostly; main axis if it still overflows).
  x = clamp(x, margin, viewport.width - margin - size.width);
  y = clamp(y, margin, viewport.height - margin - size.height);

  const vertical = side === "top" || side === "bottom";
  const ax = anchor.x + anchor.width / 2;
  const ay = anchor.y + anchor.height / 2;
  const origin = vertical
    ? { x: clamp(ax - x, 0, size.width), y: side === "bottom" ? 0 : size.height }
    : { x: side === "right" ? 0 : size.width, y: clamp(ay - y, 0, size.height) };

  const finalPlacement = (align === "center" ? side : `${side}-${align}`) as Placement;
  return { x: Math.round(x), y: Math.round(y), placement: finalPlacement, origin };
}

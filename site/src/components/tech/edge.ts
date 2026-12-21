/** Pointer tracking for the tech grid edge light: viewport pointer → cell-local px. */
export type RectLike = { left: number; top: number; width: number; height: number };

export type EdgePoint = { x: number; y: number };

/** Clamp the pointer to the cell rectangle so the highlight stays on the border. */
export function edgePoint(rect: RectLike, clientX: number, clientY: number): EdgePoint {
  const width = Math.max(rect.width, 1);
  const height = Math.max(rect.height, 1);
  const x = Math.min(width, Math.max(0, clientX - rect.left));
  const y = Math.min(height, Math.max(0, clientY - rect.top));
  return { x: Math.round(x * 10) / 10, y: Math.round(y * 10) / 10 };
}

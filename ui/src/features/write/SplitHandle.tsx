/**
 * Split handle (03A: 12 px, grip 4×36 `--c-handle`). Drags 1:1 with pointer
 * capture (grab offset respected), rubber-bands past the minimum widths, and
 * on release settles into the limit with `spring.momentum` carrying the
 * release velocity. Double-click resets the default split.
 */
import { onCleanup } from "solid-js";
import { createVelocityTracker, move, setInstant } from "~/design/motion";
import { t } from "~/i18n";
import { dragWidth, splitWidth, SPLIT } from "./model";
import s from "./ManuscriptView.module.css";

export type SplitHandleProps = {
  /** Element carrying `--editor-w`. */
  target: () => HTMLElement | undefined;
  /** Width both panes share (body − padding − handle). */
  available: () => number;
  /** Current editor width (px). */
  width: () => number;
  /** Commit a new editor width (px, already clamped). */
  onCommit: (width: number) => void;
  onReset: () => void;
};

export function SplitHandle(props: SplitHandleProps) {
  let drag: { id: number; offset: number; left: number; shown: number; vel: ReturnType<typeof createVelocityTracker> } | null = null;

  const onDown = (e: PointerEvent) => {
    if (e.button !== 0) return;
    const el = e.currentTarget as HTMLElement;
    const host = props.target();
    if (!host) return;
    e.preventDefault();
    el.setPointerCapture(e.pointerId);
    const editorLeft = host.getBoundingClientRect().left + 8;
    // Respect where the handle was grabbed: keep that offset under the pointer.
    drag = { id: e.pointerId, offset: e.clientX - (editorLeft + props.width()), left: editorLeft, shown: props.width(), vel: createVelocityTracker() };
    document.body.classList.add(s.resizing!);
  };
  const onMove = (e: PointerEvent) => {
    if (!drag || e.pointerId !== drag.id) return;
    const host = props.target();
    if (!host) return;
    const raw = e.clientX - drag.offset - drag.left;
    drag.shown = dragWidth(props.available(), raw);
    drag.vel.push(e.clientX);
    setInstant(host, { "--editor-w": `${drag.shown}px` } as never);
  };
  const onUp = (e: PointerEvent) => {
    if (!drag || e.pointerId !== drag.id) return;
    const d = drag;
    drag = null;
    document.body.classList.remove(s.resizing!);
    const host = props.target();
    const avail = props.available();
    const final = splitWidth(avail, d.shown / avail);
    if (host && Math.abs(final - d.shown) > 0.5) {
      // Rubber-banded past a limit: spring back into it with the release velocity.
      setInstant(host, { "--editor-w": `${d.shown}px` } as never);
      move(host, { "--editor-w": `${final}px` } as never, "momentum", d.vel.velocity());
    }
    props.onCommit(final);
  };

  const onKeyDown = (e: KeyboardEvent) => {
    const step = e.shiftKey ? 48 : 16;
    const dir = e.key === "ArrowLeft" ? -1 : e.key === "ArrowRight" ? 1 : 0;
    if (!dir) return;
    e.preventDefault();
    const avail = props.available();
    if (!avail) return;
    props.onCommit(splitWidth(avail, (props.width() + dir * step) / avail));
  };

  onCleanup(() => document.body.classList.remove(s.resizing!));

  return (
    <div
      class={s.handle}
      role="separator"
      aria-orientation="vertical"
      aria-label={t("write.split.label")}
      aria-valuemin={SPLIT.minEditor}
      aria-valuemax={Math.max(SPLIT.minEditor, props.available() - SPLIT.minPane)}
      aria-valuenow={Math.round(props.width())}
      tabIndex={0}
      onKeyDown={onKeyDown}
      onPointerDown={onDown}
      onPointerMove={onMove}
      onPointerUp={onUp}
      onPointerCancel={onUp}
      onDblClick={() => props.onReset()}
    >
      <div class={s.grip} />
    </div>
  );
}

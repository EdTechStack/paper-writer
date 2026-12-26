import { t } from "~/i18n";
import { KEY_LABELS } from "~/shell/keyboardMap";
/**
 * Glass selection pill (02A): "Highlight ● ● ● ●  | Add note | Quote in Ch 3".
 * Appears above the selection, originating from it (rule 3). For a selected
 * highlight the same pill changes its color, edits the note, quotes or deletes.
 * Shortcuts (handled by the column): 1–4 colors, N note, Q quote, ⌫ delete.
 */
import { For, Show } from "solid-js";
import type { HighlightColor } from "~/ipc/client";
import { COLOR_LABEL, COLORS } from "./format";
import s from "./PdfView.module.css";

export type SelectionPillProps = {
  /** Content px: horizontal centre and top of the pill. */
  x: number;
  y: number;
  origin: "top" | "bottom";
  mode: "new" | "existing";
  color: HighlightColor | null;
  quoteLabel: string;
  onColor: (c: HighlightColor) => void;
  onNote: () => void;
  onQuote: () => void;
  onDelete: () => void;
  /** B6: the owner animates the bar (y 12 → 0 + fade) and keeps it for the exit. */
  ref?: (el: HTMLElement) => void;
};

export function SelectionPill(props: SelectionPillProps) {
  // Clicks on the pill must not clear the text selection underneath.
  const keep = (e: PointerEvent) => {
    e.preventDefault();
    e.stopPropagation();
  };
  return (
    <div
      ref={(el) => props.ref?.(el)}
      class={s.pill}
      role="toolbar"
      aria-label={t("research.selection")}
      style={{ left: `${props.x}px`, top: `${props.y}px` }}
      onPointerDown={keep}
      onPointerUp={(e) => e.stopPropagation()}
    >
      <span class={s.pillLabel}>{t("research.highlight2")}</span>
      <div class={s.dots}>
        <For each={COLORS}>
          {(c, i) => (
            <button
              type="button"
              class={s.dot}
              classList={{ [s.dotCurrent!]: props.color === c }}
              data-color={c}
              aria-label={`${COLOR_LABEL[c]} (${i() + 1})`}
              title={`${COLOR_LABEL[c]} · ${i() + 1}`}
              onClick={() => props.onColor(c)}
            />
          )}
        </For>
      </div>
      <div class={s.pillDivider} />
      <button type="button" class={s.addNote} title={t("research.addNoteN")} onClick={() => props.onNote()}>
        {props.mode === "existing" ? "Edit note" : "Add note"}
      </button>
      <div class={s.pillDivider} />
      <button type="button" class={s.pillAction} title={`${props.quoteLabel} · Q`} onClick={() => props.onQuote()}>
        {props.quoteLabel}
      </button>
      <Show when={props.mode === "existing"}>
        <div class={s.pillDivider} />
        <button type="button" class={s.pillAction} title={t("research.delete", { deleteKey: KEY_LABELS.delete })} onClick={() => props.onDelete()}>
          {t("research.delete2")}
        </button>
      </Show>
    </div>
  );
}

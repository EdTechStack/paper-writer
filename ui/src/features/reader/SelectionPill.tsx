import { t } from "~/i18n";
import { KEY_LABELS, SHORTCUTS } from "~/shell/shortcuts";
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
  const keyOf = (id: string) => SHORTCUTS[id]?.split(" / ")[0];
  const withKey = (text: string, id: string, sep = " · ") => {
    const key = keyOf(id);
    return key ? `${text}${sep}${key}` : text;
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
          {(c, i) => {
            const id = `reader.highlight-${i() + 1}`;
            const key = () => keyOf(id);
            return (
              <button
                type="button"
                class={s.dot}
                classList={{ [s.dotCurrent!]: props.color === c }}
                data-color={c}
                aria-label={key() ? `${COLOR_LABEL[c]} (${key()})` : COLOR_LABEL[c]}
                title={key() ? `${COLOR_LABEL[c]} · ${key()}` : COLOR_LABEL[c]}
                onClick={() => props.onColor(c)}
              />
            );
          }}
        </For>
      </div>
      <div class={s.pillDivider} />
      <button type="button" class={s.addNote} title={withKey(t("research.addNoteN"), "reader.note")} onClick={() => props.onNote()}>
        {props.mode === "existing" ? "Edit note" : "Add note"}
      </button>
      <div class={s.pillDivider} />
      <button type="button" class={s.pillAction} title={withKey(props.quoteLabel, "reader.quote")} onClick={() => props.onQuote()}>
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

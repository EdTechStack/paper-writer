import { t } from "~/i18n";
/**
 * Note cards beside the text (03B LAM-0 / LF5-0) and the Notes window list
 * (03D MM7-0 / MMY-0): heading = paper title (or note title), "Open note" (pane;
 * same as a double-click) or the "Line 24" anchor link (window), "@key · p. 4" / "@key · cited l. 9" / "Supervisor · 31 Oct", excerpt.
 * 03B expands the selected card in place (full body + actions).
 */
import { For, Show, type JSX } from "solid-js";
import { cx } from "~/components";
import type { NoteListItem } from "~/ipc/client";
import { now } from "~/shell/stores";
import { primaryKey } from "~/lib/platform";
import { cardTitle, citedLine, dayLabel, KIND_LABEL, pageLabel } from "./model";
import s from "./NoteCards.module.css";

export type NoteCardsProps = {
  items: readonly NoteListItem[];
  selected: string | null;
  /** 03B: the selected card is expanded (`renderExpanded`). */
  expanded?: string | null;
  /** File of "This chapter" ("Line 24" only for anchors in it). */
  file: string | null;
  /** Text of `file` (for "cited l. 9"), when known. */
  fileText?: string | null;
  variant: "pane" | "window";
  /** `el` is the card that was clicked (C5 zoom source). */
  onSelect: (item: NoteListItem, el: HTMLElement) => void;
  onLine: (item: NoteListItem) => void;
  /** 03J: double-click (or ⌘↓) opens the full note. */
  onOpen?: (item: NoteListItem, el: HTMLElement) => void;
  renderExpanded?: (item: NoteListItem) => JSX.Element;
};

export function NoteCards(props: NoteCardsProps) {
  return (
    <div class={cx(s.list, s[props.variant])} role="list" aria-label={t("research.notes")}>
      <For each={props.items}>
        {(item, i) => {
          const selected = () => item.id === props.selected;
          const expanded = () => !!props.expanded && item.id === props.expanded && !!props.renderExpanded;
          const nextSelected = () => props.items[i() + 1]?.id === props.selected;
          const line = () =>
            item.anchor && !item.anchor.lost && item.anchor.file === props.file ? item.anchor.line : null;
          const sub = () => {
            if (item.paper) {
              const page = pageLabel(item.paper.page);
              if (page) return { key: item.paper.citekey, rest: page };
              const cited = props.fileText ? citedLine(props.fileText, item.paper.citekey) : null;
              return { key: item.paper.citekey, rest: cited ? `cited l. ${cited}` : null };
            }
            return { key: null, rest: `${KIND_LABEL[item.kind]} · ${dayLabel(item.updated, now())}` };
          };
          return (
            <div
              role="listitem"
              aria-current={selected() ? "true" : undefined}
              tabIndex={selected() ? 0 : -1}
              data-note={item.id}
              class={cx(s.card, selected() && s.selected, expanded() && s.expanded)}
              onClick={(e) => {
                if ((e.target as HTMLElement).closest("button, a, .cm-editor")) return;
                props.onSelect(item, e.currentTarget);
              }}
              onDblClick={(e) => {
                if (!props.onOpen || (e.target as HTMLElement).closest("button, a, .cm-editor")) return;
                props.onOpen(item, e.currentTarget);
              }}
              onKeyDown={(e) => {
                if (props.onOpen && e.key === "ArrowDown" && primaryKey(e) && e.target === e.currentTarget) {
                  e.preventDefault();
                  props.onOpen(item, e.currentTarget);
                } else if ((e.key === "Enter" || e.key === " ") && e.target === e.currentTarget) {
                  e.preventDefault();
                  props.onSelect(item, e.currentTarget);
                }
              }}
            >
              <div class={cx(s.inner, !selected() && !nextSelected() && s.divider)}>
                <div class={s.head}>
                  <div class={s.titleRow}>
                    <span class={s.title}>{cardTitle(item)}</span>
                    <Show
                      when={props.onOpen}
                      fallback={
                        <Show when={line()}>
                          <button
                            type="button"
                            class={s.line}
                            onClick={(e) => {
                              e.stopPropagation();
                              props.onLine(item);
                            }}
                          >
                            {t("research.line")} {line()}
                          </button>
                        </Show>
                      }
                    >
                      <button
                        type="button"
                        class={s.line}
                        onClick={(e) => {
                          e.stopPropagation();
                          const card = e.currentTarget.closest<HTMLElement>("[data-note]") ?? e.currentTarget;
                          props.onOpen!(item, card);
                        }}
                      >
                        {t("research.openNote")}
                      </button>
                    </Show>
                  </div>
                  <Show when={sub().key} fallback={<span class={s.kind}>{sub().rest}</span>}>
                    <span class={s.key}>
                      @{sub().key}
                      <Show when={sub().rest}>
                        <span class={s.keyRest}> · {sub().rest}</span>
                      </Show>
                    </span>
                  </Show>
                </div>
                <Show when={expanded()} fallback={<p class={s.excerpt}>{item.excerpt}</p>}>
                  {props.renderExpanded!(item)}
                </Show>
              </div>
            </div>
          );
        }}
      </For>
      <Show when={props.items.length === 0}>
        <p class={s.empty}>{t("research.noNotesHereYet")}</p>
      </Show>
    </div>
  );
}

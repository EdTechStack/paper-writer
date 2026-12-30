/**
 * Document bar (03A "Document Bar", Issue 2b §B4; Issue 12): the 34 px row
 * above the editor where the tabs used to be. Left: ‹ › file history while the
 * sidebar is collapsed; the open file as a plain-language breadcrumb ("Chapter
 * 3 · Retrieval Strategies", or "refs.bib") with the unsaved dot. Right: ONE
 * round 28 px "+" button ("Add") that opens the chapter / figure / block menu.
 */
import { onMount, Show } from "solid-js";
import { ChevronLeftSmall, ChevronRightSmall } from "~/design/icons";
import { SHORTCUTS } from "~/shell/shortcuts";
import { sidebarCollapsed } from "~/shell/ui";
import { Tooltip } from "~/components/Tooltip";
import { t } from "~/i18n";
import type { Breadcrumb } from "./model";
import s from "./DocumentBar.module.css";

const backTitle = () => {
  const key = SHORTCUTS["go.file-back"];
  return key ? t("write.docBar.backTitle", { shortcut: key }) : t("write.docBar.back");
};
const forwardTitle = () => {
  const key = SHORTCUTS["go.file-forward"];
  return key ? t("write.docBar.forwardTitle", { shortcut: key }) : t("write.docBar.forward");
};

export type DocumentBarProps = {
  crumb: Breadcrumb | null;
  /** Unsaved buffer (never shown alone: see `changed`). */
  dirty: boolean;
  /** Changed since the last version (Issue 4: the accent dot). */
  changed?: boolean;
  canBack: boolean;
  canForward: boolean;
  onBack: () => void;
  onForward: () => void;
  /** Opens the Add menu from the + button (the button is the popover anchor). */
  onAdd: (anchor: HTMLElement) => void;
  /** The + button mounted; lets deep links and Insert Block… anchor the menu before a click. */
  onAddReady?: (anchor: HTMLElement) => void;
  /** The Add menu is open (pressed look on the + button). */
  addOpen?: boolean;
  readOnly?: boolean;
};

export function DocumentBar(props: DocumentBarProps) {
  let addButton!: HTMLButtonElement;
  onMount(() => {
    if (addButton) props.onAddReady?.(addButton);
  });
  return (
    <div class={s.bar} role="toolbar" aria-label={t("write.docBar.label")}>
      <Show when={sidebarCollapsed()}>
        <div class={s.history}>
          <button
            type="button"
            class={s.arrow}
            aria-label={t("write.docBar.back")}
            title={backTitle()}
            disabled={!props.canBack}
            onClick={() => props.onBack()}
          >
            <ChevronLeftSmall />
          </button>
          <button
            type="button"
            class={s.arrow}
            aria-label={t("write.docBar.forward")}
            title={forwardTitle()}
            disabled={!props.canForward}
            onClick={() => props.onForward()}
          >
            <ChevronRightSmall />
          </button>
        </div>
      </Show>
      <div class={s.crumb}>
        <Show when={props.crumb}>
          {(c) => (
            <>
              <Show when={c().prefix}>
                <span class={s.prefix}>{c().prefix}</span>
                <span class={s.sep} aria-hidden="true">
                  ·
                </span>
              </Show>
              <span class={s.title}>{c().title}</span>
              <Show when={props.dirty || props.changed}>
                <span class={s.dot} role="img" aria-label={t("write.docBar.changed")} />
              </Show>
            </>
          )}
        </Show>
      </div>
      <Show when={!props.readOnly}>
        <div class={s.actions}>
          <Tooltip content={t("blocks.menu.add")} placement="bottom">
            <button
              ref={addButton}
              type="button"
              class={s.add}
              classList={{ [s.addOpen!]: !!props.addOpen }}
              aria-label={t("blocks.menu.add")}
              aria-haspopup="dialog"
              aria-expanded={!!props.addOpen}
              onClick={() => props.onAdd(addButton)}
            >
              <svg width="14" height="14" viewBox="0 0 14 14" aria-hidden="true">
                <path d="M7 2v10M2 7h10" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" />
              </svg>
            </button>
          </Tooltip>
        </div>
      </Show>
    </div>
  );
}

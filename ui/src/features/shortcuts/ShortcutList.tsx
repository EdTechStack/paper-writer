/** One section per group, one line per command (boards 20A–20F). */
import { For, Show, createEffect } from "solid-js";
import { cx } from "~/components/lib/overlay";
import { KeyText } from "~/components/Kbd";
import { Button } from "~/components/Button";
import { SearchLarge } from "~/design/icons";
import { t } from "~/i18n";
import { isLinux, isMac } from "~/lib/platform";
import { KEY_LABELS } from "~/shell/shortcuts";
import { KEY_SYMBOLS, MOD_SYMBOLS } from "./symbols";
import type { Command, ShortcutGroup } from "~/shell/keyboardMap";
import {
  GROUP_COLOR_VAR,
  commandLabels,
  defaultLabels,
  displacedText,
  isDisplacedCommand,
  plainLabel,
} from "./model";
import type { RecordingState } from "./types";
import s from "./shortcuts.module.css";

export type ShortcutListProps = {
  groups: Array<{ group: ShortcutGroup; title: string; commands: Command[] }>;
  query: string;
  changes: Record<string, string[]>;
  revision: number;
  recording: RecordingState | null;
  /** The "Replace it?" card is open: hide the recording hint behind it. */
  promptOpen?: boolean;
  /** New keys are being chosen: rows don't react to the pointer. */
  capturing: boolean;
  highlightIds: Set<string>;
  scrollToId: string | null;
  scrollSeq: number;
  onHoverRow: (id: string | null) => void;
  onStartRecord: (cmd: Command) => void;
  onRemove: (cmd: Command) => void;
  onReset: (cmd: Command) => void;
  onRowRef: (id: string, el: HTMLDivElement) => void;
  onClearFilter: () => void;
  quickOpenLabel: string;
};

export function ShortcutList(props: ShortcutListProps) {
  let scroller!: HTMLDivElement;
  const rows = new Map<string, HTMLDivElement>();

  createEffect(() => {
    void props.scrollSeq;
    const id = props.scrollToId;
    if (!id) return;
    queueMicrotask(() => {
      const el = rows.get(id);
      if (!el) return;
      const sr = scroller.getBoundingClientRect();
      const r = el.getBoundingClientRect();
      if (sr.height > 0 && typeof scroller.scrollTop === "number") {
        scroller.scrollTop += r.top - sr.top - (sr.height - r.height) / 2;
      } else {
        el.scrollIntoView?.({ block: "center" });
      }
    });
  });

  const rowRef = (id: string) => (el: HTMLDivElement) => {
    rows.set(id, el);
    props.onRowRef(id, el);
  };

  return (
    <div class={cx(s.listScroller, "scroll-fade-bottom")} ref={scroller} data-capturing={props.capturing ? "" : undefined}>
      <Show
        when={props.groups.length > 0}
        fallback={
          <div class={s.emptyList}>
            <SearchLarge size={21} class={s.emptyIcon} />
            <h3 class={s.emptyTitle}>{t("shortcuts.empty.title", { query: props.query.trim() })}</h3>
            <p class={s.emptyHint}>
              {t("shortcuts.empty.hint", { quickOpen: props.quickOpenLabel })}
            </p>
            <Button variant="secondary" size={30} onClick={props.onClearFilter}>
              {t("shortcuts.empty.clear")}
            </Button>
          </div>
        }
      >
        <div class={s.listLines}>
          <For each={props.groups}>
            {(group) => (
              <section class={s.section} aria-label={group.title}>
                <div class={s.sectionHeader}>
                  <span
                    class={s.sectionDot}
                    style={{ "--dot": `var(${GROUP_COLOR_VAR[group.group]})` }}
                    aria-hidden="true"
                  />
                  <h3 class={s.sectionTitle}>{group.title}</h3>
                </div>
                <For each={group.commands}>
                  {(cmd) => {
                    const rec = () => (props.recording?.commandId === cmd.id ? props.recording : null);
                    const locked = () => !!cmd.locked;
                    const changed = () =>
                      !cmd.locked && Object.prototype.hasOwnProperty.call(props.changes, cmd.id);
                    const displaced = () => {
                      void props.revision;
                      return !cmd.locked && isDisplacedCommand(cmd);
                    };
                    const labels = () => {
                      void props.revision;
                      return commandLabels(cmd);
                    };
                    const defaults = () => defaultLabels(cmd);
                    const highlighted = () => props.highlightIds.has(cmd.id);
                    return (
                      <div class={cx(s.rowWrap, rec() && s.rowWrapRecording)}>
                        <div
                          ref={rowRef(cmd.id)}
                          class={cx(
                            s.row,
                            locked() && s.rowFixed,
                            changed() && s.rowChanged,
                            rec() && s.rowRecording,
                            highlighted() && s.rowHighlight,
                            displaced() && s.rowWithSub,
                          )}
                          tabIndex={-1}
                          data-command={cmd.id}
                          data-highlight={highlighted() ? "true" : undefined}
                          onPointerEnter={() => props.onHoverRow(cmd.id)}
                          onPointerLeave={() => props.onHoverRow(null)}
                        >
                          <div class={s.rowLabelWrap}>
                            <div class={s.rowTitleLine}>
                              <span class={cx(s.rowLabel, locked() && s.rowLabelFixed)}>{cmd.label}</span>
                              <Show when={changed()}>
                                <span class={s.changedDot} aria-hidden="true" />
                              </Show>
                              <Show when={displaced()}>
                                <span class={s.newBadge}>{t("shortcuts.new")}</span>
                              </Show>
                            </div>
                            <Show when={displaced()}>
                              <span class={s.rowSub}>{displacedText(cmd)}</span>
                            </Show>
                          </div>

                          <div class={s.rowTrailing}>
                            <Show
                              when={rec()}
                              fallback={
                                <>
                                  <Show when={changed() && !locked()}>
                                    <button
                                      type="button"
                                      class={s.resetLink}
                                      onClick={() => props.onReset(cmd)}
                                    >
                                      {defaults().length > 0
                                        ? t("shortcuts.reset.to", { keys: defaults().join(" / ") })
                                        : t("shortcuts.reset.plain")}
                                    </button>
                                  </Show>
                                  <Show when={locked()}>
                                    <For each={labels()}>
                                      {(label) => (
                                        <kbd class={cx(s.capRow, s.capFixed)}>
                                          <KeyText label={label} />
                                        </kbd>
                                      )}
                                    </For>
                                  </Show>
                                  <Show when={!locked() && labels().length > 0}>
                                    <For each={labels()}>
                                      {(label) => (
                                        <button
                                          type="button"
                                          class={s.capButton}
                                          aria-label={`${plainLabel(cmd.label)}: ${label}`}
                                          onClick={() => props.onStartRecord(cmd)}
                                        >
                                          <kbd class={s.capRow}>
                                            <KeyText label={label} />
                                          </kbd>
                                        </button>
                                      )}
                                    </For>
                                  </Show>
                                  <Show when={!locked() && labels().length === 0}>
                                    <button
                                      type="button"
                                      class={s.addButton}
                                      onClick={() => props.onStartRecord(cmd)}
                                    >
                                      + {t("shortcuts.add")}
                                    </button>
                                  </Show>
                                </>
                              }
                            >
                              {(state) => (
                                <div
                                  class={cx(s.recField, state().refusal && s.recFieldRefused)}
                                  role="status"
                                  aria-label={t("shortcuts.record.field", { name: plainLabel(cmd.label) })}
                                >
                                  <span class={cx(s.recText, !state().display && s.recPlaceholder)}>
                                    {state().display || t("shortcuts.record.placeholder")}
                                  </span>
                                  <span class={s.recCaret} aria-hidden="true" />
                                </div>
                              )}
                            </Show>
                          </div>
                        </div>
                        <Show when={rec()?.refusal}>
                          {(refusal) => (
                            <div class={s.refusalLine} role="alert">
                              <span class={s.refusalIcon} aria-hidden="true">
                                !
                              </span>
                              <span>{refusal().message}</span>
                            </div>
                          )}
                        </Show>
                        <Show when={rec() && !props.promptOpen}>
                          <div class={s.recHint}>
                            {t("shortcuts.record.hint", { delete: KEY_LABELS.delete })}
                          </div>
                        </Show>
                        <Show when={rec() && !props.promptOpen && !rec()!.display && !rec()!.refusal}>
                          <div class={s.recSystemHint}>
                            {t("shortcuts.record.systemHint", {
                              system: isMac
                                ? `${MOD_SYMBOLS.mod}${KEY_SYMBOLS.tab} or ${MOD_SYMBOLS.mod}Space`
                                : isLinux
                                  ? "Alt+Tab or Super"
                                  : "Alt+Tab or Win",
                            })}
                          </div>
                        </Show>
                      </div>
                    );
                  }}
                </For>
              </section>
            )}
          </For>
        </div>
      </Show>
    </div>
  );
}

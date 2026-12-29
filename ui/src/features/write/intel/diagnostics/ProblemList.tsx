/**
 * Problem list (19D): glass panel above the status bar, left-aligned with it.
 * Rows show the friendly title, optional body and meta line, action buttons
 * ("Select Field", "Use System Fonts", …) and a quiet note. Clicking a row or
 * pressing Return on it jumps to its range; Up/Down walk the rows; the first
 * row starts highlighted.
 */
import { createMemo, createSignal, For, Show } from "solid-js";
import { Popover } from "~/components";
import { t } from "~/i18n";
import type { DiagnosticDto, FixAction, QuickFix } from "~/ipc/client";
import { runStandaloneAction } from "./fixes";
import { isFieldWarning } from "./summary";
import s from "./ProblemList.module.css";

export type ProblemListProps = {
  open: boolean;
  anchor: HTMLElement | null;
  diagnostics: readonly DiagnosticDto[];
  projectId: string;
  onClose: () => void;
  onJump: (d: DiagnosticDto) => void;
};

/** Errors first, then to-fill fields, then by file and line (same order as the status-bar list). */
export function sortProblems(diags: readonly DiagnosticDto[]): DiagnosticDto[] {
  const rank = (d: DiagnosticDto) => (d.severity === "error" ? 0 : isFieldWarning(d) ? 1 : 2);
  return [...diags].sort(
    (a, b) =>
      rank(a) - rank(b) ||
      (a.path ?? "").localeCompare(b.path ?? "") ||
      a.line - b.line,
  );
}

/** Every action fix shows as a pill, including "Select Field" on an empty-field row. */
export function actionFixes(d: DiagnosticDto): QuickFix[] {
  return d.fixes.filter((f) => f.action);
}

export function problemMeta(d: DiagnosticDto): string | null {
  if (d.meta) return d.meta;
  if (d.path) return `${d.path} · line ${d.line}`;
  return t("write.group.outsideProject");
}

export function ProblemList(props: ProblemListProps) {
  const [active, setActive] = createSignal<string | null>(null);
  const rows = createMemo(() => sortProblems(props.diagnostics));
  const rowEls = new Map<string, HTMLElement>();
  const isActive = (d: DiagnosticDto) => (active() ?? rows()[0]?.id) === d.id;

  const targetOf = (d: DiagnosticDto) => (d.path ? { path: d.path, from: d.from, to: d.to } : undefined);

  /** Close the list, then act. Closing takes the host's props away, so read them first. */
  const act = (d: DiagnosticDto, action: FixAction | null | undefined) => {
    const { projectId, onJump } = props;
    props.onClose();
    if (action) void runStandaloneAction(projectId, action, targetOf(d));
    else onJump(d);
  };

  const jump = (d: DiagnosticDto) => act(d, d.fixes.find((f) => f.action?.kind === "select-range")?.action);

  return (
    <Popover
      open={props.open}
      onClose={props.onClose}
      anchor={props.anchor}
      placement="top-start"
      material="glass"
      width={380}
      label={t("write.intel.problems")}
      class={s.popover}
    >
      <div class={s.head}>{t("write.intel.problems")}</div>
      <Show when={rows().length} fallback={<div class={s.empty}>{t("write.intel.noProblems")}</div>}>
        <For each={rows()}>
          {(d) => (
            <div
              ref={(el) => rowEls.set(d.id, el)}
              class={isActive(d) ? `${s.row} ${s.active}` : s.row}
              role={d.path ? "button" : undefined}
              tabIndex={d.path ? 0 : undefined}
              onClick={() => d.path && jump(d)}
              onFocus={() => setActive(d.id)}
              onKeyDown={(e) => {
                if (e.key === "ArrowDown" || e.key === "ArrowUp") {
                  e.preventDefault();
                  const list = rows();
                  const i = list.findIndex((x) => x.id === d.id);
                  const next = list[(i + (e.key === "ArrowDown" ? 1 : -1) + list.length) % list.length];
                  if (next && next.id !== d.id) {
                    setActive(next.id);
                    rowEls.get(next.id)?.focus();
                  }
                  return;
                }
                // Keys on a button inside the row belong to the button.
                if (e.target !== e.currentTarget) return;
                if (d.path && (e.key === "Enter" || e.key === " ")) {
                  e.preventDefault();
                  jump(d);
                }
              }}
              onMouseEnter={() => setActive(d.id)}
            >
              <span class={d.severity === "error" ? `${s.dot} ${s.dotError}` : s.dot} />
              <div class={s.content}>
                <div class={s.title}>{d.title}</div>
                <Show when={d.body || d.suggestion}>
                  <div class={s.body}>
                    {d.body}
                    <Show when={d.suggestion}>
                      {" "}
                      <span class={s.suggestion}>{d.suggestion}</span>?
                    </Show>
                  </div>
                </Show>
                <div class={s.meta}>{problemMeta(d)}</div>
                <Show when={actionFixes(d).length}>
                  <div class={s.actions}>
                    <For each={actionFixes(d)}>
                      {(fix) => (
                        <button
                          type="button"
                          class={s.pill}
                          onClick={(e) => {
                            e.stopPropagation();
                            act(d, fix.action);
                          }}
                        >
                          {fix.title}
                        </button>
                      )}
                    </For>
                  </div>
                </Show>
                <Show when={d.note}>
                  <div class={s.note}>{d.note}</div>
                </Show>
              </div>
            </div>
          )}
        </For>
      </Show>
    </Popover>
  );
}

/**
 * Problem list (19D): glass panel above the status bar. Rows show the friendly
 * title, optional body and meta line, action buttons (hidden for the row's own
 * "Select this range" click) and a quiet note. Clicking a row jumps to its
 * range; the first row starts highlighted.
 */
import { createMemo, createSignal, For, Show } from "solid-js";
import { Popover } from "~/components";
import { t } from "~/i18n";
import type { DiagnosticDto, QuickFix } from "~/ipc/client";
import { runStandaloneAction } from "./fixes";
import s from "./ProblemList.module.css";

export type ProblemListProps = {
  open: boolean;
  anchor: HTMLElement | null;
  diagnostics: readonly DiagnosticDto[];
  projectId: string;
  onClose: () => void;
  onJump: (d: DiagnosticDto) => void;
};

/** Errors first, then by file and line (same order as the status-bar list). */
export function sortProblems(diags: readonly DiagnosticDto[]): DiagnosticDto[] {
  return [...diags].sort(
    (a, b) =>
      Number(b.severity === "error") - Number(a.severity === "error") ||
      (a.path ?? "").localeCompare(b.path ?? "") ||
      a.line - b.line,
  );
}

/** Visible action buttons: row-click actions ("select-range") have no pill. */
export function actionFixes(d: DiagnosticDto): QuickFix[] {
  return d.fixes.filter((f) => f.action && f.action.kind !== "select-range");
}

export function problemMeta(d: DiagnosticDto): string | null {
  if (d.meta) return d.meta;
  if (d.path) return `${d.path} · line ${d.line}`;
  return t("write.group.outsideProject");
}

export function ProblemList(props: ProblemListProps) {
  const [active, setActive] = createSignal<string | null>(null);
  const rows = createMemo(() => sortProblems(props.diagnostics));
  const isActive = (d: DiagnosticDto) => (active() ?? rows()[0]?.id) === d.id;

  const jump = (d: DiagnosticDto) => {
    const pick = d.fixes.find((f) => f.action?.kind === "select-range");
    if (pick?.action) void runStandaloneAction(props.projectId, pick.action);
    else props.onJump(d);
  };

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
              class={isActive(d) ? `${s.row} ${s.active}` : s.row}
              role={d.path ? "button" : undefined}
              tabIndex={d.path ? 0 : undefined}
              onClick={() => d.path && jump(d)}
              onKeyDown={(e) => {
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
                            if (fix.action) void runStandaloneAction(props.projectId, fix.action);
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

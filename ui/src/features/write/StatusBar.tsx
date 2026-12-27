/**
 * Editor status bar (03A / 03E, 36 px glass pill on the bottom line): compile
 * state, diagnostics counter, package downloads; then word count (click
 * toggles chapter/total) and "Ln 24, Col 46".
 */
import { createEffect, createSignal, on, onCleanup, Show } from "solid-js";
import { Spinner } from "~/components/Spinner";
import bottom from "~/components/BottomBar.module.css";
import { cx } from "~/components/lib/overlay";
import { t, tn } from "~/i18n";
import type { CompileEvent, DiagnosticDto, EngineState, PackageProgressEvent } from "~/ipc/client";
import { announce } from "~/shell/LiveRegion";
import { COMPILING_DELAY_MS, compileStatus, compileStatusLabel, formatWords, packageLabel } from "./model";
import { warningSummary } from "./intel/diagnostics/summary";
import s from "./StatusBar.module.css";

export type StatusBarProps = {
  status: EngineState;
  compile: CompileEvent | null;
  packages: PackageProgressEvent[];
  /** Words of the current chapter / of all chapters (null = unknown). */
  words: { chapter: number | null; total: number | null };
  wordsMode: "chapter" | "total";
  onToggleWords: () => void;
  cursor: { line: number; col: number } | null;
  /** File in the editor (its errors are shown first). */
  currentPath: string | null;
  /** LaTeX project: engine name + "Installing …" package copy. */
  latex?: boolean;
  onJumpToError: (d: DiagnosticDto) => void;
  onOpenDiagnostics: (anchor: HTMLElement) => void;
};

export function StatusBar(props: StatusBarProps) {
  // How long the engine has been compiling (spinner only after 300 ms).
  const [compilingFor, setCompilingFor] = createSignal(0);
  let timer: ReturnType<typeof setTimeout> | undefined;
  createEffect(
    on(
      () => props.status,
      (st) => {
        clearTimeout(timer);
        setCompilingFor(0);
        if (st === "compiling") timer = setTimeout(() => setCompilingFor(COMPILING_DELAY_MS), COMPILING_DELAY_MS);
      },
    ),
  );
  onCleanup(() => clearTimeout(timer));

  const state = () =>
    compileStatus(
      props.status,
      props.compile,
      compilingFor(),
      props.currentPath,
      props.latex ? (props.compile?.engine_label ?? null) : null,
    );
  const summary = () => warningSummary(props.compile?.diagnostics ?? [], props.compile?.warnings ?? 0);
  const pkg = () => packageLabel(props.packages, props.latex);
  /** LaTeX package install replaces the compile state (03M). */
  const installing = () => (props.latex ? pkg() : null);
  /** Other warnings replace the green "Compiled" state with amber "2 warnings · line 9". */
  const warnsPrimary = () => {
    const kind = state().kind;
    return !installing() && !!props.compile && (kind === "compiled" || kind === "compiling") && summary().replacesCompiled;
  };
  const diag = () => {
    if (installing()) return null;
    const sum = summary();
    if (state().kind === "errors") return sum.total ? tn("write.status.warnings", sum.total) : null;
    if (warnsPrimary()) return null;
    if (!props.compile) return null;
    if (!sum.total) return t("write.status.noErrors");
    return sum.label;
  };
  const words = () => (props.wordsMode === "total" ? props.words.total : props.words.chapter);
  let barEl: HTMLElement | undefined;

  // VoiceOver: only the outcome ("Compiled" / "2 errors"), never the spinner
  // states of a compile that happens every few keystrokes. `announce` drops
  // identical repeats per key, so typing fast does not chatter.
  createEffect(
    on(
      () => state().kind,
      (kind) => {
        if (kind === "compiled") announce(t("write.announce.compiled"), { key: "compile" });
        else if (kind === "errors") {
          const s = state();
          if (s.kind === "errors") announce(tn("write.announce.errors", s.count), { key: "compile" });
        }
      },
      { defer: true },
    ),
  );

  return (
    <footer
      ref={barEl}
      class={cx(s.bar, bottom.bar, bottom.line, bottom.left)}
      aria-label={t("write.status.label")}
    >
      <Show
        when={warnsPrimary()}
        fallback={
          <Show
            when={!installing() && state().kind === "errors"}
            fallback={
              <div class={s.item} role="status" aria-live="polite">
                <Show
                  when={
                    !installing() &&
                    (state().kind === "compiling" || state().kind === "restarting" || state().kind === "starting")
                  }
                  fallback={
                    <Show
                      when={installing()}
                      fallback={
                        <span
                          class={cx(
                            s.dot,
                            state().kind === "compiled" && s.ok,
                            (state().kind === "crashed" || state().kind === "not-installed") && s.bad,
                          )}
                        />
                      }
                    >
                      <Spinner size={10} />
                    </Show>
                  }
                >
                  <Spinner size={10} />
                </Show>
                <span class={s.text}>{installing() ?? compileStatusLabel(state())}</span>
              </div>
            }
          >
            {(() => {
              const st = state() as Extract<ReturnType<typeof state>, { kind: "errors" }>;
              return (
                <button
                  type="button"
                  class={cx(s.item, s.error)}
                  disabled={!st.first.path}
                  title={st.first.title}
                  onClick={() => props.onJumpToError(st.first)}
                >
                  <span class={cx(s.dot, s.bad)} />
                  <span>{compileStatusLabel(st)}</span>
                </button>
              );
            })()}
          </Show>
        }
      >
        <button
          type="button"
          class={cx(s.item, s.link, s.warning)}
          onClick={() => barEl && props.onOpenDiagnostics(barEl)}
        >
          <span class={cx(s.dot, s.warnDot)} />
          <span>{summary().label}</span>
        </button>
      </Show>
      <Show when={diag()}>
        <button
          type="button"
          class={cx(s.text, s.link, summary().fieldOnly && !warnsPrimary() && s.fields)}
          onClick={() => barEl && props.onOpenDiagnostics(barEl)}
        >
          {diag()}
        </button>
      </Show>
      <Show when={!installing() && !!pkg()}>
        <span class={s.text}>{pkg()}</span>
      </Show>
      <Show when={diag() && words() !== null}>
        <span class={s.divider} aria-hidden="true" />
      </Show>
      <div class={s.spacer} />
      <Show when={words() !== null}>
        <button
          type="button"
          class={cx(s.text, s.link)}
          title={props.wordsMode === "total" ? t("write.status.wordsTotalTitle") : t("write.status.wordsChapterTitle")}
          onClick={() => props.onToggleWords()}
        >
          {formatWords(words()!)}
          {props.wordsMode === "total" ? t("write.status.totalSuffix") : ""}
        </button>
      </Show>
      <Show when={props.cursor}>
        <span class={s.pos}>{t("write.status.position", { line: props.cursor!.line, col: props.cursor!.col })}</span>
      </Show>
    </footer>
  );
}

import { createSignal, For, Match, onMount, Show, Switch } from "solid-js";
import { ProgressBar, StatusIcon } from "~/components";
import { ClockSmall } from "~/design/icons";
import { byteProgress, etaLabel, etaSeconds, install, retry, startInstall, statusOf, type InstallRow } from "../install";
import type { StepProps } from "../steps";
import { StepLayout } from "../StepLayout";
import { componentIdsFor, isFixture, onboarding } from "../state";
import { t } from "~/i18n";
import s from "./Installing.module.css";
import ui from "./shared.module.css";

function Trailing(props: { row: InstallRow }) {
  const st = () => props.row.state;
  return (
    <Switch fallback={<span class={s.trailing}>{t("shell.onboarding.installing.waiting")}</span>}>
      <Match when={statusOf(st()) === "done"}>
        <span class={`${s.trailing} ${s.done}`}>{t("shell.onboarding.installing.done")}</span>
      </Match>
      <Match when={st().phase === "downloading" && st()}>
        {(d) => {
          const p = d() as Extract<InstallRow["state"], { phase: "downloading" }>;
          return <span class={`${s.trailing} ${s.active}`}>{byteProgress(p.bytes, p.total || props.row.size)}</span>;
        }}
      </Match>
      <Match when={st().phase === "verifying"}>
        <span class={`${s.trailing} ${s.active}`}>{t("shell.onboarding.installing.verifying")}</span>
      </Match>
      <Match when={st().phase === "installing"}>
        <span class={`${s.trailing} ${s.active}`}>{t("shell.onboarding.installing.installing")}</span>
      </Match>
      <Match when={st().phase === "failed"}>
        <span class={`${s.trailing} ${s.failed}`} title={st().phase === "failed" ? (st() as { reason: string }).reason : undefined}>
          {t("shell.onboarding.installing.failed")}{" "}
          <button type="button" class={s.retry} onClick={() => void retry(props.row.id)}>
            {t("shell.onboarding.installing.retry")}
          </button>
        </span>
      </Match>
    </Switch>
  );
}

function Row(props: { row: InstallRow }) {
  const status = () => statusOf(props.row.state);
  const fraction = () => {
    const st = props.row.state;
    return st.phase === "downloading" && st.total > 0 ? st.bytes / st.total : null;
  };
  return (
    <div class={`${ui.listRow} ${s.row}`} classList={{ [s.waiting!]: status() === "waiting" }}>
      <StatusIcon state={status()} />
      <div class={s.body}>
        <div class={s.titleLine}>
          <span class={s.title}>
            {props.row.id === "tex" ? `LaTeX · ${props.row.label} ${props.row.version}` : props.row.label}
          </span>
          <Show when={props.row.id === "typst-engine"}>
            <span class={s.version}>{props.row.version}</span>
          </Show>
        </div>
        <Show when={props.row.detail}>
          <span class={s.detail}>{props.row.detail}</span>
        </Show>
        <Show when={fraction() !== null}>
          <ProgressBar value={fraction()!} height={4} track="row" class={s.bar} label={`${props.row.label} download`} />
        </Show>
      </div>
      <Trailing row={props.row} />
    </div>
  );
}

/** Fallback "Show details" lines when Rust hasn't sent log lines yet. */
function detailLines(): string[] {
  if (install.logs.length) return install.logs;
  return install.rows.map((r) => `${r.id} ${r.version} · ${Math.max(1, Math.round(r.size / (1 << 20)))} MB · ${r.state.phase}`);
}

/** 11D Setting up Typst / LaTeX: live install rows; Continue is enabled right away. */
export function Installing(props: StepProps) {
  const [details, setDetails] = createSignal(false);

  onMount(() => {
    if (!isFixture() && install.rows.length === 0)
      void startInstall(componentIdsFor(onboarding.engine, onboarding.match));
  });

  const title = () => {
    if (onboarding.engine === "latex") return "Setting up LaTeX";
    if (onboarding.engine === "both") return "Setting up Typst and LaTeX";
    return t("shell.onboarding.installing.title");
  };

  const summary = () => {
    const eta = etaLabel(etaSeconds());
    if (install.running && eta) return { icon: true, text: eta };
    if (install.rows.length && install.rows.every((r) => statusOf(r.state) === "done")) return { icon: false, text: "Everything is installed." };
    if (install.rows.some((r) => r.state.phase === "failed") && !install.running)
      return { icon: false, text: "Some downloads didn’t finish. Retry now, or later in Settings." };
    if (install.running) return { icon: true, text: "Starting downloads…" };
    return null;
  };

  return (
    <StepLayout
      mark={40}
      title={title()}
      subtitle="You can keep going — we’ll finish in the background."
      primary={{ label: "Continue", onClick: props.next }}
      below={
        <button type="button" class={ui.link} aria-expanded={details()} onClick={() => setDetails((v) => !v)}>
          {details() ? t("shell.onboarding.installing.hideDetails") : t("shell.onboarding.installing.showDetails")}
        </button>
      }
    >
      <div class={ui.list}>
        <For each={install.rows}>{(row) => <Row row={row} />}</For>
        <Show when={summary()}>
          {(sum) => (
            <div class={s.eta}>
              <Show when={sum().icon}>
                <ClockSmall size={13} color="var(--c-text-4)" />
              </Show>
              <span>{sum().text}</span>
            </div>
          )}
        </Show>
        <Show when={details()}>
          <ul class={s.log} aria-label={t("shell.onboarding.installing.details")}>
            <For each={detailLines()}>{(line) => <li>{line}</li>}</For>
          </ul>
        </Show>
      </div>
    </StepLayout>
  );
}

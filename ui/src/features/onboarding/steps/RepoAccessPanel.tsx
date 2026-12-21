import { Match, Show, Switch, type JSX } from "solid-js";
import { Button, Spinner, StatusIcon } from "~/components";
import { t } from "~/i18n";
import { wait } from "../repoAccess";
import type { BrowserSetup } from "../state";
import s from "./GithubConnected.module.css";
import ui from "./shared.module.css";

/** Where each browser step stands. `active` = the user's next thing to do. */
export type StepState = "active" | "opened" | "pending" | "done";

/** Which of the two github.com steps comes next (`null` = both opened or done). */
export function nextBrowserStep(
  setup: Pick<BrowserSetup, "installed" | "repo_exists">,
  opened: { create: boolean; access: boolean },
): "create" | "access" | null {
  const repoReady = setup.installed && setup.repo_exists;
  if (!repoReady && !opened.create) return "create";
  if (!opened.access) return "access";
  return null;
}

function StepRow(props: {
  n: number;
  state: StepState;
  title: string;
  detail: JSX.Element;
  onOpen: () => void;
}) {
  return (
    <div class={`${ui.listRow} ${s.stepRow}`} classList={{ [s.stepActive!]: props.state === "active" }}>
      <Switch
        fallback={
          <span class={s.stepNum} classList={{ [s.stepNumActive!]: props.state === "active" }} aria-hidden="true">
            {props.n}
          </span>
        }
      >
        <Match when={props.state === "done" || props.state === "opened"}>
          <StatusIcon state="done" />
        </Match>
      </Switch>
      <div class={s.stepBody}>
        <span class={s.stepTitle} classList={{ [s.stepTitleMuted!]: props.state === "pending" }}>
          <span class="sr-only">
            {t("shell.onboarding.repo.step", { n: props.n })}
            {props.state === "active" ? t("shell.onboarding.repo.nextStep") : ""}:{" "}
          </span>
          {props.title}
        </span>
        <span class={s.stepDetail}>{props.detail}</span>
      </div>
      <div class={s.stepTrailing}>
        <Switch>
          <Match when={props.state === "done"}>
            <span class={s.stepDone}>{t("shell.onboarding.repo.done")}</span>
          </Match>
          <Match when={props.state === "active"}>
            <span class={s.stepNext}>{t("shell.onboarding.repo.next")}</span>
          </Match>
          <Match when={props.state === "opened"}>
            <Button variant="plain" size={30} onClick={props.onOpen}>
              {t("shell.onboarding.repo.openAgain")}
            </Button>
          </Match>
        </Switch>
      </div>
    </div>
  );
}

/**
 * 11F browser steps (two rows in the 11D/11F list style): 1. create the
 * repository on github.com (form prefilled), 2. give Paper Writer access to
 * only this repository. The user's next step is highlighted and is also the
 * big primary button below (see GithubConnected); steps they already opened
 * get a check. The status line tracks `github_wait_repo_access`.
 */
export function RepoAccessPanel(props: {
  setup: BrowserSetup;
  opened: { create: boolean; access: boolean };
  onOpen: (step: "create" | "access") => void;
}) {
  const repoReady = () => props.setup.installed && props.setup.repo_exists;
  const next = () => nextBrowserStep(props.setup, props.opened);
  const full = () => `github.com/${props.setup.owner}/${props.setup.name}`;
  const createState = (): StepState =>
    repoReady() ? "done" : next() === "create" ? "active" : props.opened.create ? "opened" : "pending";
  const accessState = (): StepState => (next() === "access" ? "active" : props.opened.access ? "opened" : "pending");
  return (
    <div class={s.steps}>
      <div class={ui.list} style={{ width: "auto" }}>
        <StepRow
          n={1}
          state={createState()}
          title={t("shell.onboarding.repo.createTitle")}
          onOpen={() => props.onOpen("create")}
          detail={
            <Switch
              fallback={
                <>
                  {t("shell.onboarding.repo.createDetailBefore")}
                  <span class={s.mono}>{props.setup.name}</span>
                  {t("shell.onboarding.repo.createDetailAfter")}
                </>
              }
            >
              <Match when={repoReady()}>
                <span class={s.mono}>{full()}</span> {t("shell.onboarding.repo.readyAfter")}
              </Match>
              <Match when={createState() === "opened"}>
                {t("shell.onboarding.repo.opened")}
              </Match>
            </Switch>
          }
        />
        <StepRow
          n={2}
          state={accessState()}
          title={t("shell.onboarding.repo.accessTitle")}
          onOpen={() => props.onOpen("access")}
          detail={
            <Show
              when={accessState() === "opened"}
              fallback={
                <>
                  {t("shell.onboarding.repo.accessDetailBefore")}{" "}
                  <span class={s.mono}>{props.setup.name}</span>
                  {t("shell.onboarding.repo.accessDetailAfter")}
                </>
              }
            >
              {t("shell.onboarding.repo.accessOpenedBefore")} <span class={s.mono}>{props.setup.name}</span>{" "}
              {t("shell.onboarding.repo.accessOpenedAfter")}
            </Show>
          }
        />
      </div>
      <div class={s.waitLine} role="status">
        <Switch>
          <Match when={wait().phase === "waiting" && next() !== null}>
            <span>{t("shell.onboarding.repo.autoContinue")}</span>
          </Match>
          <Match when={wait().phase === "waiting"}>
            <Spinner size={14} label={t("shell.onboarding.repo.checking")} />
            <span>
              {t("shell.onboarding.repo.waitingBefore")}{" "}
              <span class={s.mono}>{full()}</span> {t("shell.onboarding.repo.waitingAfter")}
            </span>
          </Match>
          <Match when={wait().phase === "timeout"}>
            <span>{t("shell.onboarding.repo.timeout")}</span>
          </Match>
          <Match when={wait().phase === "failed" && wait()}>
            {(w) => <span class={s.waitError}>{(w() as { message: string }).message}</span>}
          </Match>
        </Switch>
      </div>
    </div>
  );
}

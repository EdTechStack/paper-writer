import { For, Match, onMount, Switch, type JSX } from "solid-js";
import { Kbd, Spinner } from "~/components";
import { CheckHero, CheckLarge } from "~/design/icons";
import { openNewProject } from "~/features/projects/newProjectRequest";
import { dispatch } from "~/shell/actions";
import { bootstrap } from "~/shell/stores";
import { SHORTCUTS } from "~/shell/shortcuts";
import { computer } from "~/lib/platform";
import { install, retry, startInstall, statusOf } from "../install";
import { finishOnboarding } from "../nav";
import type { StepProps } from "../steps";
import { StepLayout } from "../StepLayout";
import { componentIdsFor, firstName, isFixture, kindFromDegree, onboarding, templateFor } from "../state";
import { formatSize } from "~/features/projects/newProjectForm";
import { t } from "~/i18n";
import s from "./AllSet.module.css";

type RowStatus = "done" | "active" | "failed" | "none";

/** Status of an install row for the summary (`done` when nothing tracks it). */
function componentStatus(id: string): RowStatus {
  const row = install.rows.find((r) => r.id === id);
  if (!row) return isFixture() ? "done" : "active";
  const st = statusOf(row.state);
  return st === "waiting" ? "active" : st;
}

function Trailing(props: { status: RowStatus; retryId?: string }) {
  return (
    <span class={s.trailing}>
      <Switch>
        <Match when={props.status === "done"}>
          <CheckLarge size={16} color="var(--c-success)" />
        </Match>
        <Match when={props.status === "active"}>
          <Spinner size={16} label={t("shell.onboarding.allSet.installing")} />
        </Match>
        <Match when={props.status === "failed"}>
          <button type="button" class={s.retry} onClick={() => props.retryId && void retry(props.retryId)}>
            {t("shell.onboarding.allSet.retry")}
          </button>
        </Match>
      </Switch>
    </span>
  );
}

const tries = (): Array<{ keys: string; label: string }> =>
  [
    { keys: SHORTCUTS["search.palette"], label: "Search everything" },
    { keys: "@", label: "Cite while you write" },
    { keys: SHORTCUTS["version.save"], label: "Save a version" },
  ].filter((row): row is { keys: string; label: string } => !!row.keys);

/** 11G You're all set: summary (live install spinners), 3 things to try, Create my project. */
export function AllSet(props: StepProps) {
  void props;
  onMount(() => {
    if (!isFixture() && install.rows.length === 0)
      void startInstall(componentIdsFor(onboarding.engine, onboarding.match));
  });

  const templateId = () => (onboarding.match ? `template:${onboarding.match.template_id}` : null);
  const texRow = () =>
    install.rows.find((row) => row.id === "tex") ?? bootstrap()?.components.components.find((row) => row.id === "tex");
  // The LaTeX templates are built in, so no install row means ready.
  const latexTemplateStatus = (): RowStatus =>
    install.rows.some((row) => row.id === "template:latex-thesis")
      ? componentStatus("template:latex-thesis")
      : "done";
  const bothStatus = (): RowStatus => {
    const typst = componentStatus("typst-engine");
    const tex = componentStatus("tex");
    if (typst === "failed" || tex === "failed") return "failed";
    return typst === "done" && tex === "done" ? "done" : "active";
  };

  const writingRow = (): { value: JSX.Element; status: RowStatus; retryId?: string } => {
    if (onboarding.engine === "latex") {
      const row = texRow();
      const meta = row ? `${row.label} ${row.version}, ${formatSize(row.size)}` : t("shell.onboarding.allSet.texLive");
      return {
        value: (
          <>
            {t("shell.onboarding.allSet.latex")} <span class={s.faint}>{`· ${meta}`}</span>
          </>
        ),
        status: componentStatus("tex"),
        retryId: "tex",
      };
    }
    if (onboarding.engine === "both") {
      const failed = ["typst-engine", "tex"].find((id) => componentStatus(id) === "failed");
      return {
        value: (
          <>
            {t("shell.onboarding.allSet.typstAndLatex")}{" "}
            <span class={s.faint}>{t("shell.onboarding.allSet.bothSetUp")}</span>
          </>
        ),
        status: bothStatus(),
        retryId: failed,
      };
    }
    return { value: "Typst", status: componentStatus("typst-engine"), retryId: "typst-engine" };
  };

  const rows = (): Array<{ label: string; value: JSX.Element; mono?: boolean; muted?: boolean; status: RowStatus; retryId?: string }> => [
    { label: "Writing with", ...writingRow() },
    onboarding.engine === "latex"
      ? {
          label: "Template",
          value: "LaTeX Thesis",
          status: latexTemplateStatus(),
          retryId: "template:latex-thesis",
        }
      : onboarding.engine === "both"
        ? {
            label: "Template",
            value: onboarding.match ? "Münster thesis (Typst) + LaTeX Thesis" : "Plain report + LaTeX Thesis",
            status: latexTemplateStatus(),
            retryId: "template:latex-thesis",
          }
        : onboarding.match
          ? { label: "Template", value: "Münster thesis (unofficial)", status: componentStatus(templateId()!), retryId: templateId()! }
          : { label: "Template", value: "Plain report", status: "done" },
    onboarding.pendingRepo
      ? {
          label: "Backups",
          value: `github.com/${onboarding.pendingRepo.owner}/${onboarding.pendingRepo.name}`,
          mono: true,
          status: "done",
        }
      : onboarding.backupChoice === "local"
        ? { label: "Backups", value: `Only on this ${computer}`, status: "done" }
        : { label: "Backups", value: "Not set up — turn on anytime in Settings", muted: true, status: "none" },
    onboarding.library
      ? {
          label: "Library",
          value: `${onboarding.library.imported.toLocaleString("en-US")} papers imported from ${onboarding.library.source}`,
          status: "done",
        }
      : { label: "Library", value: "Empty — add papers anytime", muted: true, status: "none" },
  ];

  const create = async () => {
    const degree = onboarding.profile.degree;
    const { templateId: tid, templateVariant } = templateFor(onboarding.match, degree, onboarding.engine);
    const repo = onboarding.pendingRepo;
    await finishOnboarding();
    openNewProject({
      kind: kindFromDegree(degree),
      engine: onboarding.engine === "latex" ? "latex" : "typst",
      templateId: tid,
      templateVariant,
      github: repo ? { remote: repo.clone_url, private: repo.private } : null,
      source: t("newProject.source.onboarding"),
    });
  };

  const openExisting = async () => {
    await finishOnboarding();
    dispatch("project.open");
  };

  const name = firstName();

  return (
    <StepLayout
      mark={
        <span class={s.medallion}>
          <span class={s.medallionCore}>
            <CheckHero size={22} color="var(--c-bg)" />
          </span>
        </span>
      }
      title={name ? `You’re all set, ${name}` : "You’re all set"}
      subtitle="Here’s what we set up. You can change any of it later in Settings."
      primary={{ label: "Create my project", onClick: () => void create() }}
      below={
        <button type="button" class={s.link} onClick={() => void openExisting()}>
          {t("shell.onboarding.allSet.openExisting")}
        </button>
      }
    >
      <div class={s.summary}>
        <For each={rows()}>
          {(row) => (
            <div class={s.row}>
              <span class={s.label}>{row.label}</span>
              <span class={s.value} classList={{ [s.mono!]: !!row.mono, [s.muted!]: !!row.muted }}>
                {row.value}
              </span>
              <Trailing status={row.status} retryId={row.retryId} />
            </div>
          )}
        </For>
      </div>
      <div class={s.tries}>
        <span class={s.eyebrow}>{t("shell.onboarding.allSet.tries")}</span>
        <div class={s.tryRow}>
          <For each={tries()}>
            {(t) => (
              <span class={s.try}>
                <Kbd keys={t.keys} variant="key" class={t.keys === "@" ? s.at : undefined} />
                <span>{t.label}</span>
              </span>
            )}
          </For>
        </div>
      </div>
    </StepLayout>
  );
}

import { createSignal, For, Show } from "solid-js";
import { Pill, RadioGroup, type RadioOption } from "~/components";
import { CheckBold, GitHub, Laptop } from "~/design/icons";
import { SHORTCUTS } from "~/shell/shortcuts";
import { computer } from "~/lib/platform";
import { clearFlowError, flow, sheetOpen, signIn } from "../deviceFlow";
import type { StepProps } from "../steps";
import { StepLayout } from "../StepLayout";
import { onboarding, saveOnboarding, setOnboarding, type BackupChoice } from "../state";
import { t } from "~/i18n";
import s from "./VersionControl.module.css";
import ui from "./shared.module.css";

const historySubtitle = () => {
  const save = SHORTCUTS["version.save"];
  return save ? t("shell.onboarding.versionControl.history", { save }) : t("shell.onboarding.versionControl.historyPlain");
};

const BULLETS = [
  "Backs up a few minutes after you change something",
  `Open your project on another ${computer}`,
  "You own the repository",
];

/** 11E Never lose your work: GitHub backup (device flow) or only on this Mac. */
export function VersionControl(props: StepProps) {
  const [choice, setChoice] = createSignal<BackupChoice>(onboarding.backupChoice ?? "github");

  const commit = (c: BackupChoice) => {
    setOnboarding({ backupChoice: c, decidedLater: false });
    void saveOnboarding({ backup_choice: c });
  };

  const primary = async () => {
    if (choice() === "local") {
      commit("local");
      props.next();
      return;
    }
    // Already signed in (remembered account): straight to 11F ("Switch account" re-authenticates).
    if (onboarding.account) {
      commit("github");
      props.next();
      return;
    }
    const account = await signIn();
    if (!account) return;
    setOnboarding("account", account);
    commit("github");
    props.next();
  };

  const later = () => {
    setOnboarding({ backupChoice: null, decidedLater: true });
    void saveOnboarding({ backup_choice: null });
    props.next();
  };

  const options: RadioOption<BackupChoice>[] = [
    {
      value: "github",
      title: "Back up to your own GitHub",
      icon: <GitHub size={17} color="var(--c-text)" />,
      badge: (
        <Pill tone="accent-outline" shape="pill">
          {t("shell.onboarding.versionControl.free")}
        </Pill>
      ),
      description: `A private repository only you can see. Safe even if your ${computer} breaks. PDFs stay on this ${computer}.`,
      extra: (
        <ul class={s.bullets}>
          <For each={BULLETS}>
            {(b) => (
              <li class={s.bullet}>
                <CheckBold size={12} strokeWidth={1.7} color="var(--c-accent)" />
                <span>{b}</span>
              </li>
            )}
          </For>
        </ul>
      ),
    },
    {
      value: "local",
      title: `Only on this ${computer}`,
      icon: <Laptop size={17} color="var(--c-text)" />,
      description: "Simple and offline. History stays in the project folder.",
    },
  ];

  const error = () => {
    const f = flow();
    return f.phase === "error" ? f.message : null;
  };

  return (
    <StepLayout
      mark={40}
      title={t("shell.onboarding.versionControl.title")}
      subtitle={historySubtitle()}
      primary={{
        label: choice() === "github" ? "Connect GitHub" : "Continue",
        icon: choice() === "github" ? <GitHub size={16} color="var(--c-bg)" /> : undefined,
        loading: sheetOpen(),
        onClick: () => void primary(),
      }}
      below={
        <div class={s.below}>
          <Show when={choice() === "github"}>
            <span class={ui.helper}>{t("shell.onboarding.versionControl.signIn")}</span>
          </Show>
          <Show when={error()}>
            <span class={ui.error} role="alert">
              {error()}
            </span>
          </Show>
          <button type="button" class={`${ui.link} ${s.later}`} onClick={later}>
            {t("shell.onboarding.versionControl.later")}
          </button>
        </div>
      }
    >
      <RadioGroup
        variant="card"
        label={t("shell.onboarding.versionControl.label")}
        options={options}
        value={choice()}
        onChange={(c) => {
          clearFlowError();
          setChoice(c);
        }}
        class={s.cards}
      />
    </StepLayout>
  );
}

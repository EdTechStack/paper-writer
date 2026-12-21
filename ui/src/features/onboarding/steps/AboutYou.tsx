import { createEffect, on, onCleanup, onMount, Show } from "solid-js";
import { Pill, SegmentedControl, TextField, Tooltip, UNOFFICIAL_DISCLAIMER } from "~/components";
import { CheckBold } from "~/design/icons";
import { call, commands, type Degree, type WritingLanguage } from "~/ipc/client";
import type { StepProps } from "../steps";
import { StepLayout } from "../StepLayout";
import { defaultRepoName, fixtureFocus, isFixture, onboarding, saveProfile, setOnboarding, updateProfile } from "../state";
import { t } from "~/i18n";
import s from "./AboutYou.module.css";
import ui from "./shared.module.css";

export const MATCH_DEBOUNCE_MS = 250;

const DEGREES: Array<{ value: Degree; label: string }> = [
  { value: "bachelor", label: "Bachelor" },
  { value: "master", label: "Master" },
  { value: "phd", label: "PhD" },
  { value: "other", label: "Other" },
];

const LANGUAGES: Array<{ value: WritingLanguage; label: string }> = [
  { value: "english", label: "English" },
  { value: "german", label: "German" },
  { value: "both", label: "Both" },
];

/**
 * Keep `onboarding.match` in sync with the university field
 * (`templates_match_university`, debounced; stale answers dropped).
 */
export function useUniversityMatch() {
  let timer: ReturnType<typeof setTimeout> | undefined;
  let seq = 0;
  createEffect(
    on(
      () => onboarding.profile.university ?? "",
      (u) => {
        if (isFixture()) return;
        clearTimeout(timer);
        const mine = ++seq;
        if (u.trim().length < 3) {
          setOnboarding("match", null);
          return;
        }
        timer = setTimeout(async () => {
          const r = await call(commands.templatesMatchUniversity(u.trim()));
          if (mine === seq) setOnboarding("match", r.ok ? r.data : null);
        }, MATCH_DEBOUNCE_MS);
      },
    ),
  );
  onCleanup(() => clearTimeout(timer));
}

/** 11B About you. */
export function AboutYou(props: StepProps) {
  let nameInput: HTMLInputElement | undefined;
  useUniversityMatch();
  onMount(() => !isFixture() && nameInput?.focus({ preventScroll: true }));

  const setDegree = (degree: Degree) => {
    // Keep the 11F default repo name in step with the degree until the user edits it.
    if (onboarding.repo.name === defaultRepoName(onboarding.profile.degree)) setOnboarding("repo", "name", defaultRepoName(degree));
    updateProfile({ degree });
  };

  const submit = () => {
    void saveProfile();
    props.next();
  };

  const chip = () => (
    <Show when={onboarding.match}>
      {(m) => (
        <Tooltip content={<span class={s.tip}>{t("shell.onboarding.about.unofficial")} {m().disclaimer ?? UNOFFICIAL_DISCLAIMER}</span>} placement="top">
          <Pill shape="pill-md" tone="success" icon={<CheckBold size={12} />} tabIndex={0}>
            {m().label}
          </Pill>
        </Tooltip>
      )}
    </Show>
  );

  return (
    <StepLayout
      mark={40}
      title={t("shell.onboarding.about.title")}
      subtitle="This goes on your title page and into your citations. You can change it later."
      primary={{ label: "Continue", onClick: submit }}
      below={
        <button type="button" class={ui.link} onClick={() => props.next()}>
          {t("shell.onboarding.about.later")}
        </button>
      }
    >
      <div class={s.form}>
        <TextField
          label={t("shell.onboarding.about.name")}
          value={onboarding.profile.name ?? ""}
          onInput={(name) => updateProfile({ name })}
          inputRef={(el) => (nameInput = el)}
          autocomplete="name"
        />
        <TextField
          label={t("shell.onboarding.about.university")}
          value={onboarding.profile.university ?? ""}
          onInput={(university) => updateProfile({ university })}
          focused={fixtureFocus() === "university"}
          suffix={onboarding.match ? chip() : undefined}
        />
        <TextField label={t("shell.onboarding.about.field")} value={onboarding.profile.field ?? ""} onInput={(field) => updateProfile({ field })} />
        <div class={s.pair}>
          <div class={s.group}>
            <span class={s.label} id="ob-degree">
              {t("shell.onboarding.about.degree")}
            </span>
            <SegmentedControl
              variant="form"
              label={t("shell.onboarding.about.degree")}
              options={DEGREES}
              value={(onboarding.profile.degree ?? "") as Degree}
              onChange={setDegree}
            />
          </div>
          <div class={`${s.group} ${s.lang}`}>
            <span class={s.label}>{t("shell.onboarding.about.language")}</span>
            <SegmentedControl
              variant="form"
              label={t("shell.onboarding.about.language")}
              options={LANGUAGES}
              value={(onboarding.profile.writing_language ?? "") as WritingLanguage}
              onChange={(writing_language) => updateProfile({ writing_language })}
            />
          </div>
        </div>
      </div>
    </StepLayout>
  );
}

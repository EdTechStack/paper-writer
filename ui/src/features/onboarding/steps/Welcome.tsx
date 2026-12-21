import { For } from "solid-js";
import { FeatureHistory, FeatureLibrary, FeatureWrite, type IconComponent } from "~/design/icons";
import type { StepProps } from "../steps";
import { StepLayout } from "../StepLayout";
import { t } from "~/i18n";
import s from "./Welcome.module.css";

const FEATURES: Array<{ icon: IconComponent; title: string; body: string }> = [
  { icon: FeatureLibrary, title: "Library & highlights", body: "Your papers, highlights and notes in one spot." },
  { icon: FeatureWrite, title: "Write with live preview", body: "See the finished PDF update as you type." },
  { icon: FeatureHistory, title: "Every version saved", body: "Go back to any earlier draft, whenever you like." },
];

/** 11A Welcome. */
export function Welcome(props: StepProps) {
  return (
    <StepLayout
      mark={96}
      title={t("shell.onboarding.welcome.title")}
      subtitle="Read papers, write your thesis and keep every version safe — all in one place."
      primary={{ label: "Get started", onClick: props.next }}
      below={<span class={s.note}>{t("shell.onboarding.welcome.note")}</span>}
    >
      <ul class={s.features}>
        <For each={FEATURES}>
          {(f) => (
            <li class={s.feature}>
              <span class={s.tile}>
                <f.icon size={18} color="var(--c-accent)" />
              </span>
              <span class={s.text}>
                <span class={s.featureTitle}>{f.title}</span>
                <span class={s.featureBody}>{f.body}</span>
              </span>
            </li>
          )}
        </For>
      </ul>
    </StepLayout>
  );
}
